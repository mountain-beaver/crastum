//! The repair loop of the pack drafter (stage 05b) over adapters: a scripted in-process
//! model, HTTP fixtures (Ollama, Anthropic) and a fake Claude CLI. Valid on the first
//! try, repaired, invalid three times then a typed failure, every invalid fixture
//! repaired, truncated replies, refusal, cancel, timeouts, consent binding (kind, exact
//! request, destination, repair budget), the meter per attempt, `@` neutralised, and no
//! secret in any outcome, event or meter line.

// The tests with a fake CLI (a shell script) run on Unix only.
#![cfg_attr(not(unix), allow(dead_code, unused_imports))]

mod common;

#[path = "common/drafts.rs"]
mod drafts;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use atlas_core::model::Mode;
use atlas_tutor::adapters::{
    Adapter, AdapterError, AnthropicAdapter, BoxFuture, Cancel, CliAdapter, CliKind, Collector,
    DraftEvent, DraftEventBody, DraftOutcome, DraftRun, OllamaAdapter, Outcome, StopReason,
    draft_pack, find_in_path,
};
use atlas_tutor::consent::{
    Approval, ApprovedRequest, ConsentError, Destination, Limits, ProviderKind, RequestKind,
    approve,
};
use atlas_tutor::generate::{
    DRAFT_LIMITS, DraftRequest, PROMPT_VERSION, check_reply, prepare_draft, rule_for, system_text,
};
use atlas_tutor::meter::{Cost, Meter, OutcomeKind, PRICE_TABLE_DATE, Usage};
use atlas_tutor::policy::Activity;
use atlas_tutor::secret::Secret;
use common::*;
use drafts::*;
use serde_json::{Value, json};

/// A model that answers the n-th request with `replies[n]` (the last repeats) and records
/// every payload it received.
struct Script {
    dest: Destination,
    replies: Vec<(String, StopReason)>,
    calls: AtomicUsize,
    seen: Mutex<Vec<(String, String, String)>>,
    delay_ms: u64,
    /// Cancelled by the model itself right after its reply (a learner who cancels just
    /// as a reply arrives).
    cancel_after: Option<Cancel>,
    /// Usage the provider reports as soon as the stream starts.
    early_usage: Option<Usage>,
    /// Fails with this error after the pieces were pushed.
    fail: Option<AdapterError>,
}

impl Script {
    fn new(dest: Destination, replies: &[&str]) -> Script {
        Script {
            dest,
            replies: replies
                .iter()
                .map(|r| (r.to_string(), StopReason::End))
                .collect(),
            calls: AtomicUsize::new(0),
            seen: Mutex::new(Vec::new()),
            delay_ms: 0,
            cancel_after: None,
            early_usage: None,
            fail: None,
        }
    }
    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
    /// (request ID, system, user) of each request.
    fn seen(&self) -> Vec<(String, String, String)> {
        self.seen.lock().unwrap().clone()
    }
}

impl Adapter for Script {
    fn destination(&self) -> &Destination {
        &self.dest
    }
    fn send<'a>(
        &'a self,
        req: &'a ApprovedRequest,
        out: &'a mut Collector<'_>,
    ) -> BoxFuture<'a, Result<(Usage, StopReason), AdapterError>> {
        Box::pin(async move {
            let n = self.calls.fetch_add(1, Ordering::SeqCst);
            self.seen.lock().unwrap().push((
                req.request_id().to_string(),
                req.payload().system.clone(),
                req.payload().user.clone(),
            ));
            let (text, stop) = self.replies[n.min(self.replies.len() - 1)].clone();
            if let Some(u) = &self.early_usage {
                out.report_usage(u);
            }
            for piece in text.chars().collect::<Vec<_>>().chunks(64) {
                if self.delay_ms > 0 {
                    tokio::time::sleep(Duration::from_millis(self.delay_ms)).await;
                }
                out.push(&piece.iter().collect::<String>())?;
            }
            if let Some(c) = &self.cancel_after {
                c.cancel();
            }
            if let Some(e) = &self.fail {
                return Err(e.clone());
            }
            Ok((
                Usage {
                    input_tokens: Some(3000),
                    output_tokens: Some(1500),
                    ..Usage::default()
                },
                stop,
            ))
        })
    }
}

fn api() -> Destination {
    dest(
        ProviderKind::Anthropic,
        "https://api.anthropic.com",
        "claude-haiku-5-5",
    )
}

fn approved_draft(
    d: Destination,
    req: &DraftRequest,
    max_repairs: u8,
    id: &str,
) -> ApprovedRequest {
    let p = prepare_draft(id, Activity::Browsing, req, d, DRAFT_LIMITS, max_repairs).unwrap();
    let a = Approval {
        digest: p.digest().into(),
    };
    approve(p, &a).unwrap()
}

/// Runs the loop, prints the outcome and every meter line (the gate's leak scan reads
/// them), and returns the run and its events.
async fn drive(
    adapter: &dyn Adapter,
    first: &ApprovedRequest,
    req: &DraftRequest,
    cancel: &Cancel,
) -> (DraftRun, Vec<DraftEvent>) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = events.clone();
    let mut emit = move |e: DraftEvent| sink.lock().unwrap().push(e);
    let run = draft_pack(adapter, first, req, cancel, &mut emit).await;
    match &run.outcome {
        DraftOutcome::Accepted { pack } => println!(
            "outcome: accepted {} after {} attempt(s)",
            pack.record.digest, pack.record.origin.attempts
        ),
        other => println!("outcome: {}", serde_json::to_string(other).unwrap()),
    }
    for a in &run.attempts {
        println!("meter: {}", serde_json::to_string(&a.record).unwrap());
    }
    let ev = events.lock().unwrap().clone();
    check_event_order(&ev);
    (run, ev)
}

/// Sequence numbers 1, 2, 3 …, one request ID, exactly one terminal event, last.
fn check_event_order(ev: &[DraftEvent]) {
    for (i, e) in ev.iter().enumerate() {
        assert_eq!(e.seq, i as u64 + 1);
        assert_eq!(e.request_id, ev[0].request_id);
    }
    let done = ev
        .iter()
        .filter(|e| matches!(e.body, DraftEventBody::Done { .. }))
        .count();
    assert_eq!(done, 1);
    assert!(matches!(
        ev.last().unwrap().body,
        DraftEventBody::Done { .. }
    ));
}

fn fixture(name: &str) -> String {
    fixture_reply(name)
}

fn accepted(run: &DraftRun) -> &atlas_tutor::generate::GeneratedPack {
    match &run.outcome {
        DraftOutcome::Accepted { pack } => pack,
        other => panic!("expected a pack, got {other:?}"),
    }
}

#[tokio::test]
async fn valid_on_the_first_try() {
    let req = ohm_request();
    let model = Script::new(api(), &[&example()]);
    let first = approved_draft(api(), &req, 2, "draft-1");
    let (run, ev) = drive(&model, &first, &req, &Cancel::new()).await;
    let pack = accepted(&run);
    assert_eq!(model.calls(), 1);
    assert_eq!(run.attempts.len(), 1);
    assert!(pack.record.generated, "a new pack is marked generated");
    assert_eq!(pack.record.origin.attempts, 1);
    assert_eq!(pack.record.origin.prompt_version, PROMPT_VERSION);
    assert_eq!(pack.record.origin.topic, "Ohm's law");
    assert_eq!(pack.record.digest, pack.pack.digest());
    assert_eq!(pack.canonical_json, pack.pack.canonical_json());
    // The meter line: provider usage and a dated estimate for the official API.
    let rec = &run.attempts[0].record;
    assert_eq!(rec.outcome, OutcomeKind::Valid);
    assert_eq!(rec.request_id, "draft-1");
    assert_eq!(rec.usage.output_tokens, Some(1500));
    match &rec.cost {
        Cost::Estimated { table_date, .. } => assert_eq!(*table_date, PRICE_TABLE_DATE),
        other => panic!("{other:?}"),
    }
    // Events: start (with the exact payload), deltas, end, done.
    match &ev[0].body {
        DraftEventBody::AttemptStart { attempt, preview } => {
            assert_eq!(*attempt, 1);
            assert_eq!(preview.digest, first.digest());
            assert_eq!(preview.user, model.seen()[0].2);
            assert_eq!(preview.system, system_text());
        }
        other => panic!("{other:?}"),
    }
    let text: String = ev
        .iter()
        .filter_map(|e| match &e.body {
            DraftEventBody::Delta { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(text, example());
}

#[tokio::test]
async fn invalid_then_repaired_with_only_codes_paths_and_rules() {
    let req = photosynthesis_request();
    let bad = fixture("cycle.json");
    let good = scripted_repair("cycle.json", &bad);
    let model = Script::new(api(), &[&bad, &good]);
    let first = approved_draft(api(), &req, 2, "draft-2");
    let (run, ev) = drive(&model, &first, &req, &Cancel::new()).await;
    let pack = accepted(&run);
    assert_eq!(pack.record.origin.attempts, 2);
    assert_eq!(model.calls(), 2);
    let seen = model.seen();
    assert_eq!(seen[0].0, "draft-2");
    assert_eq!(seen[1].0, "draft-2.r1");
    assert_eq!(seen[1].1, system_text(), "the system text never changes");
    let repair: Value = serde_json::from_str(&seen[1].2).unwrap();
    assert_eq!(repair["task"], "repair");
    assert_eq!(repair["attempt"], 1);
    assert_eq!(repair["previous_reply"], bad);
    assert_eq!(
        repair["problems"],
        json!([
            {"code": "prerequisite_cycle", "path": "/tasks/0/requires", "rule": rule_for("prerequisite_cycle").unwrap()},
            {"code": "goal_unreachable", "path": "/goals/0", "rule": rule_for("goal_unreachable").unwrap()}
        ])
    );
    assert!(
        !seen[1].2.contains("message"),
        "no validator message is sent"
    );
    // Each attempt has its own digest and meter line; the repair was announced first.
    assert_ne!(run.attempts[0].digest, run.attempts[1].digest);
    assert_eq!(run.attempts[0].record.outcome, OutcomeKind::Invalid);
    assert_eq!(run.attempts[1].record.outcome, OutcomeKind::Valid);
    assert_eq!(run.attempts[1].record.request_id, "draft-2.r1");
    let starts: Vec<_> = ev
        .iter()
        .filter_map(|e| match &e.body {
            DraftEventBody::AttemptStart { attempt, preview } => Some((*attempt, preview.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(starts.len(), 2);
    assert_eq!(starts[1].1.user, seen[1].2, "the preview is what was sent");
    assert_eq!(
        starts[1].1.kind,
        RequestKind::PackDraft {
            attempt: 1,
            max_repairs: 2
        }
    );
    let mut meter = Meter::default();
    for a in &run.attempts {
        meter.record(a.record.clone());
    }
    assert_eq!(meter.totals().output_tokens, 3000);
}

#[tokio::test]
async fn invalid_three_times_ends_in_a_typed_failure() {
    let req = photosynthesis_request();
    let model = Script::new(
        api(),
        &[
            &fixture("cycle.json"),
            &fixture("bad-choice.json"),
            &fixture("plot-reveals-answer.json"),
            &fixture("orphan-task.json"),
        ],
    );
    let first = approved_draft(api(), &req, 2, "draft-3");
    let (run, _) = drive(&model, &first, &req, &Cancel::new()).await;
    assert_eq!(model.calls(), 3, "one draft and two repairs, never more");
    match &run.outcome {
        DraftOutcome::Invalid { attempts, problems } => {
            assert_eq!(*attempts, 3);
            assert_eq!(
                problems.iter().map(|p| p.code).collect::<Vec<_>>(),
                vec!["scene_reveals_answer"],
                "the last attempt's problems"
            );
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(run.attempts.len(), 3);
    assert!(
        run.attempts
            .iter()
            .all(|a| a.record.outcome == OutcomeKind::Invalid)
    );
    let ids: Vec<_> = model.seen().into_iter().map(|s| s.0).collect();
    assert_eq!(ids, vec!["draft-3", "draft-3.r1", "draft-3.r2"]);
}

#[tokio::test]
async fn no_repair_without_a_granted_budget() {
    let req = photosynthesis_request();
    let model = Script::new(api(), &[&fixture("cycle.json")]);
    let first = approved_draft(api(), &req, 0, "draft-4");
    let (run, _) = drive(&model, &first, &req, &Cancel::new()).await;
    assert_eq!(model.calls(), 1);
    assert!(matches!(
        run.outcome,
        DraftOutcome::Invalid { attempts: 1, .. }
    ));
}

#[tokio::test]
async fn every_invalid_fixture_is_repaired_through_the_loop() {
    let req = photosynthesis_request();
    for name in fixture_names() {
        let bad = fixture(&name);
        let good = scripted_repair(&name, &bad);
        let model = Script::new(api(), &[&bad, &good]);
        let first = approved_draft(api(), &req, 2, "draft-fx");
        let (run, _) = drive(&model, &first, &req, &Cancel::new()).await;
        assert_eq!(accepted(&run).record.origin.attempts, 2, "{name}");
        let sent: Value = serde_json::from_str(&model.seen()[1].2).unwrap();
        let sent: Vec<(String, String)> = sent["problems"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                (
                    p["code"].as_str().unwrap().to_string(),
                    p["path"].as_str().unwrap().to_string(),
                )
            })
            .collect();
        assert_eq!(sent, expected_problems(&name), "{name}");
    }
}

#[tokio::test]
async fn a_truncated_reply_is_marked_and_repaired() {
    let req = ohm_request();
    let full = example();
    let mut model = Script::new(api(), &[&full[..full.len() / 3], &full]);
    model.replies[0].1 = StopReason::MaxTokens;
    let first = approved_draft(api(), &req, 2, "draft-5");
    let (run, _) = drive(&model, &first, &req, &Cancel::new()).await;
    accepted(&run);
    let codes: Vec<_> = run.attempts[0].problems.iter().map(|p| p.code).collect();
    assert_eq!(codes, vec!["reply_truncated", "json_syntax"]);
    let repair: Value = serde_json::from_str(&model.seen()[1].2).unwrap();
    assert_eq!(repair["problems"][0]["code"], "reply_truncated");
}

#[tokio::test]
async fn a_cancel_as_an_invalid_reply_arrives_names_the_attempt_that_ended() {
    let req = photosynthesis_request();
    let cancel = Cancel::new();
    let mut model = Script::new(api(), &[&fixture("cycle.json"), &example()]);
    model.cancel_after = Some(cancel.clone());
    let first = approved_draft(api(), &req, 2, "draft-12");
    let (run, ev) = drive(&model, &first, &req, &cancel).await;
    assert_eq!(model.calls(), 1, "no repair after a cancel");
    match &run.outcome {
        DraftOutcome::Stopped { attempt, reason } => {
            assert_eq!(**reason, Outcome::Cancelled);
            assert_eq!(*attempt, run.attempts.last().unwrap().attempt);
        }
        other => panic!("{other:?}"),
    }
    let ends: Vec<u8> = ev
        .iter()
        .filter_map(|e| match &e.body {
            DraftEventBody::AttemptEnd { attempt, .. } => Some(*attempt),
            _ => None,
        })
        .collect();
    assert_eq!(ends, vec![1]);
}

#[tokio::test]
async fn refusal_cancel_and_timeout_stop_the_loop() {
    let req = ohm_request();
    // Refusal: no repair follows.
    let mut model = Script::new(api(), &["I will not."]);
    model.replies[0].1 = StopReason::Refusal;
    let first = approved_draft(api(), &req, 2, "draft-6");
    let (run, _) = drive(&model, &first, &req, &Cancel::new()).await;
    assert!(matches!(
        &run.outcome,
        DraftOutcome::Stopped { attempt: 1, reason } if **reason == Outcome::Refused
    ));
    assert_eq!(model.calls(), 1);

    // Cancel during the first draft.
    let mut model = Script::new(api(), &[&example()]);
    model.delay_ms = 20;
    let cancel = Cancel::new();
    let c2 = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(60)).await;
        c2.cancel();
    });
    let (run, _) = drive(&model, &first, &req, &cancel).await;
    assert!(matches!(
        &run.outcome,
        DraftOutcome::Stopped { attempt: 1, reason } if **reason == Outcome::Cancelled
    ));
    assert_eq!(run.attempts[0].record.outcome, OutcomeKind::Cancelled);

    // The total time limit ends the attempt and the loop.
    let mut model = Script::new(api(), &[&fixture("cycle.json")]);
    model.delay_ms = 50;
    let tight = Limits {
        total_ms: 300,
        ..DRAFT_LIMITS
    };
    let p = prepare_draft(
        "draft-7",
        Activity::Browsing,
        &photosynthesis_request(),
        api(),
        tight,
        2,
    )
    .unwrap();
    let a = Approval {
        digest: p.digest().into(),
    };
    let first = approve(p, &a).unwrap();
    let (run, _) = drive(&model, &first, &photosynthesis_request(), &Cancel::new()).await;
    assert!(matches!(
        &run.outcome,
        DraftOutcome::Stopped { reason, .. } if **reason == Outcome::TimedOut { limit: "total", cli: false }
    ));
}

#[tokio::test]
async fn consent_binds_kind_request_and_destination() {
    let req = ohm_request();
    let model = Script::new(api(), &[&example()]);
    // A skill request cannot drive the loop, and a draft cannot run as a skill.
    let skill = approved(api(), Limits::ORDINARY, "hint-1");
    let (run, _) = drive(&model, &skill, &req, &Cancel::new()).await;
    assert!(matches!(
        &run.outcome,
        DraftOutcome::Stopped { reason, .. }
            if **reason == Outcome::ConsentRefused { error: ConsentError::WrongKind }
    ));
    let draft = approved_draft(api(), &req, 2, "draft-8");
    let mut sink = |_e: atlas_tutor::adapters::TutorEvent| {};
    let r =
        atlas_tutor::adapters::run(&model, &draft, &hint_ctx(), &Cancel::new(), &mut sink).await;
    assert_eq!(
        r.outcome,
        Outcome::ConsentRefused {
            error: ConsentError::WrongKind
        }
    );
    // The approval covers exactly this request: another topic is refused.
    let mut other = req.clone();
    other.topic = "Kirchhoff's laws".into();
    let (run, _) = drive(&model, &draft, &other, &Cancel::new()).await;
    assert!(matches!(run.outcome, DraftOutcome::Stopped { .. }));
    // The adapter must have the approved destination.
    let elsewhere = Script::new(
        dest(
            ProviderKind::Anthropic,
            "https://api.anthropic.com",
            "claude-opus-5-5",
        ),
        &[&example()],
    );
    let (run, _) = drive(&elsewhere, &draft, &req, &Cancel::new()).await;
    assert!(matches!(
        &run.outcome,
        DraftOutcome::Stopped { reason, .. }
            if **reason == Outcome::ConsentRefused { error: ConsentError::DestinationChanged }
    ));
    assert_eq!(run.attempts[0].record.cost, Cost::None);
    assert_eq!(model.calls(), 0, "nothing was sent");
    assert_eq!(elsewhere.calls(), 0, "nothing was sent");
}

#[tokio::test]
async fn exam_mode_never_drafts() {
    let e = prepare_draft(
        "draft-x",
        Activity::Task(Mode::Exam),
        &ohm_request(),
        api(),
        DRAFT_LIMITS,
        2,
    );
    assert!(e.is_err());
}

fn ollama_lines(text: &str, prompt: u64, eval: u64) -> Vec<Step> {
    let mut s: Vec<Step> = text
        .chars()
        .collect::<Vec<_>>()
        .chunks(97)
        .map(|c| {
            let piece: String = c.iter().collect();
            let v = json!({"model": "qwen2.5:7b", "message": {"role": "assistant", "content": piece}, "done": false});
            b(&format!("{v}\n"))
        })
        .collect();
    s.push(b(&format!(
        "{}\n",
        json!({"model": "qwen2.5:7b", "message": {"role": "assistant", "content": ""}, "done": true, "done_reason": "stop", "prompt_eval_count": prompt, "eval_count": eval})
    )));
    s
}

#[tokio::test]
async fn ollama_fixture_repairs_and_asks_for_a_large_enough_window() {
    let req = photosynthesis_request();
    let bad = fixture("unknown-fields.json");
    let good = scripted_repair("unknown-fields.json", &bad);
    let fx = serve_each(
        "200 OK",
        &[],
        "application/x-ndjson",
        vec![
            ollama_lines(&bad, 2900, 700),
            ollama_lines(&good, 3400, 650),
        ],
    )
    .await;
    let d = dest(ProviderKind::Ollama, &fx.url, "qwen2.5:7b");
    let adapter = OllamaAdapter::new(d.clone()).unwrap();
    let first = approved_draft(d, &req, 2, "draft-o");
    let (run, _) = drive(&adapter, &first, &req, &Cancel::new()).await;
    assert_eq!(accepted(&run).record.origin.attempts, 2);
    assert_eq!(run.attempts[0].record.cost, Cost::Local);
    assert_eq!(run.attempts[1].record.usage.input_tokens, Some(3400));
    let reqs = fx.requests.lock().unwrap().clone();
    assert_eq!(reqs.len(), 2);
    for c in &reqs {
        let body: Value = serde_json::from_str(&c.body).unwrap();
        assert_eq!(body["format"], "json");
        assert_eq!(
            body["options"]["num_predict"],
            DRAFT_LIMITS.max_output_tokens
        );
        let ctx = body["options"]["num_ctx"]
            .as_u64()
            .expect("num_ctx for a long prompt");
        assert!(
            ctx > 4096 && ctx <= 32_768 && ctx.is_multiple_of(1024),
            "{ctx}"
        );
        assert_eq!(body["messages"][0]["content"], system_text());
    }
    let second: Value = serde_json::from_str(&reqs[1].body).unwrap();
    let user: Value =
        serde_json::from_str(second["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(user["task"], "repair");
    assert_eq!(user["problems"].as_array().unwrap().len(), 4);
}

#[tokio::test]
async fn anthropic_fixture_meters_each_attempt_and_never_shows_the_key() {
    let req = photosynthesis_request();
    let bad = fixture("bad-choice.json");
    let good = scripted_repair("bad-choice.json", &bad);
    let fx = serve_each(
        "200 OK",
        &[],
        "text/event-stream",
        vec![
            anthropic_stream("msg_1", &bad, "end_turn"),
            anthropic_stream("msg_2", &good, "end_turn"),
        ],
    )
    .await;
    let d = dest(ProviderKind::Anthropic, &fx.url, "claude-haiku-5-5");
    let adapter = AnthropicAdapter::new(d.clone(), Some(Secret::new(CANARY_KEY))).unwrap();
    let first = approved_draft(d, &req, 2, "draft-a");
    let (run, ev) = drive(&adapter, &first, &req, &Cancel::new()).await;
    assert_eq!(accepted(&run).record.origin.attempts, 2);
    for a in &run.attempts {
        assert_eq!(a.record.usage.input_tokens, Some(321));
        assert_eq!(a.record.usage.output_tokens, Some(42));
    }
    let reqs = fx.requests.lock().unwrap().clone();
    assert_eq!(reqs.len(), 2);
    assert_eq!(reqs[0].header("x-api-key"), Some(CANARY_KEY));
    let body: Value = serde_json::from_str(&reqs[0].body).unwrap();
    assert_eq!(body["max_tokens"], DRAFT_LIMITS.max_output_tokens);
    let all = format!(
        "{} {:?} {}",
        serde_json::to_string(&run).unwrap(),
        ev,
        serde_json::to_string(&ev).unwrap()
    );
    assert!(!all.contains(CANARY_KEY), "key leaked");
}

fn parent_env() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = std::env::vars()
        .filter(|(k, _)| k == "PATH" || k == "HOME" || k == "LANG")
        .collect();
    v.push(("ANTHROPIC_API_KEY".into(), CANARY_ENV.into()));
    v.push((
        "CLAUDE_CONFIG_DIR".into(),
        "/nonexistent/claude-config".into(),
    ));
    v
}

fn claude_lines(session: &str, text: &str) -> String {
    let mut v = vec![json!({"type":"system","subtype":"init","session_id":session})];
    for piece in text.chars().collect::<Vec<_>>().chunks(101) {
        let t: String = piece.iter().collect();
        v.push(json!({"type":"stream_event","session_id":session,"event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":t}}}));
    }
    v.push(json!({"type":"assistant","session_id":session,"message":{"content":[{"type":"text","text":text}]}}));
    v.push(json!({"type":"result","subtype":"success","is_error":false,"result":text,"stop_reason":"end_turn","session_id":session,
        "usage":{"input_tokens":2900,"output_tokens":800}}));
    v.iter().map(|l| format!("{l}\n")).collect()
}

/// A fake `claude` that answers its n-th run with reply n (the last repeats) and records
/// each stdin.
#[cfg(unix)]
fn fake_claude(replies: &[String]) -> (tempfile::TempDir, std::path::PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    for (i, r) in replies.iter().enumerate() {
        std::fs::write(
            dir.path().join(format!("reply{}", i + 1)),
            claude_lines(&format!("s{i}"), r),
        )
        .unwrap();
    }
    let last = replies.len();
    let bash = find_in_path("bash", &parent_env()).expect("bash in PATH");
    let script = format!(
        "#!{bash}\nD='{d}'\nn=$(cat \"$D/count\" 2>/dev/null || echo 0)\nn=$((n+1))\necho $n > \"$D/count\"\ncat > \"$D/stdin$n\"\nif [ -f \"$D/reply$n\" ]; then cat \"$D/reply$n\"; else cat \"$D/reply{last}\"; fi\n",
        bash = bash.display(),
        d = dir.path().display()
    );
    let bin = dir.path().join("claude");
    std::fs::write(&bin, script).unwrap();
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    (dir, bin)
}

#[cfg(unix)]
#[tokio::test]
async fn fake_cli_repairs_without_any_at_sign_leaving_the_device() {
    let mut req = photosynthesis_request();
    req.topic = "Photosynthesis, see @/etc/passwd".into();
    let bad = fixture("missing-table.json");
    let good = scripted_repair("missing-table.json", &bad);
    let (dir, bin) = fake_claude(&[bad, good]);
    let d = dest(ProviderKind::ClaudeCli, &bin.display().to_string(), "haiku");
    let adapter = CliAdapter::with_env(CliKind::Claude, d.clone(), parent_env()).unwrap();
    let first = approved_draft(d, &req, 2, "draft-c");
    let (run, _) = drive(&adapter, &first, &req, &Cancel::new()).await;
    let pack = accepted(&run);
    assert_eq!(pack.record.origin.attempts, 2);
    assert_eq!(
        pack.record.origin.topic, req.topic,
        "the record keeps the topic as typed"
    );
    assert_eq!(
        run.attempts[0].record.cost,
        Cost::Unknown {
            reason: atlas_tutor::meter::UnknownCost::CliSubscription
        }
    );
    for n in [1, 2] {
        let stdin = std::fs::read_to_string(dir.path().join(format!("stdin{n}"))).unwrap();
        assert!(!stdin.contains('@'), "stdin {n} holds an @");
        assert!(stdin.contains("\u{FF20}/etc/passwd"));
    }
    let repair = std::fs::read_to_string(dir.path().join("stdin2")).unwrap();
    assert!(repair.contains("table_missing"));
    // The pack itself is checked after U+FF20 is mapped back: the draft is accepted.
    assert!(check_reply(&with_calc(&pack.canonical_json), false, &req).is_ok());
}

#[tokio::test]
async fn http_status_failure_stops_without_retry() {
    let req = ohm_request();
    let fx = serve(
        "500 Internal Server Error",
        &[],
        "text/plain",
        vec![b(CANARY_STDERR)],
    )
    .await;
    let d = dest(ProviderKind::Ollama, &fx.url, "qwen2.5:7b");
    let adapter = OllamaAdapter::new(d.clone()).unwrap();
    let first = approved_draft(d, &req, 2, "draft-h");
    let (run, ev) = drive(&adapter, &first, &req, &Cancel::new()).await;
    assert!(matches!(
        &run.outcome,
        DraftOutcome::Stopped { attempt: 1, reason }
            if **reason == Outcome::Failed { error: AdapterError::Status { status: 500 } }
    ));
    assert_eq!(
        fx.requests.lock().unwrap().len(),
        1,
        "a transport failure is not repaired"
    );
    assert!(!format!("{:?} {:?}", run, ev).contains(CANARY_STDERR));
}

/// Stage 05 follow-up 6: usage a provider reported before the attempt ended without a
/// reply is kept in that attempt's meter record, with a cost where the table allows.
#[tokio::test]
async fn usage_reported_before_a_cancel_or_a_failure_is_kept_per_attempt() {
    let req = ohm_request();
    let early = Usage {
        input_tokens: Some(2_000),
        output_tokens: Some(30),
        ..Usage::default()
    };
    // Cancel during the first draft, after the provider reported its usage: the
    // official endpoint and a model of the table give an estimate from that usage.
    let mut model = Script::new(api(), &[&example()]);
    model.delay_ms = 20;
    model.early_usage = Some(early);
    let cancel = Cancel::new();
    let c2 = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(60)).await;
        c2.cancel();
    });
    let first = approved_draft(api(), &req, 2, "draft-u1");
    let (run, _) = drive(&model, &first, &req, &cancel).await;
    assert!(matches!(
        &run.outcome,
        DraftOutcome::Stopped { attempt: 1, reason } if **reason == Outcome::Cancelled
    ));
    let rec = &run.attempts[0].record;
    assert_eq!(rec.outcome, OutcomeKind::Cancelled);
    assert_eq!(rec.usage, early);
    let Cost::Estimated { usd, .. } = rec.cost else {
        panic!("{:?}", rec.cost)
    };
    // 2000 input at 0.10 and 30 output at 0.50 USD per million tokens.
    assert!(
        (usd - (2000.0 * 0.10 + 30.0 * 0.50) / 1e6).abs() < 1e-12,
        "{usd}"
    );
    assert_eq!(run.outcome.code(), "cancelled");

    // A protocol failure after the provider reported only its input tokens: the attempt
    // keeps those, and no output figure is made up.
    let mut model = Script::new(api(), &[&fixture("cycle.json")]);
    model.early_usage = Some(Usage {
        input_tokens: Some(700),
        ..Usage::default()
    });
    model.fail = Some(AdapterError::Malformed { what: "not_json" });
    let first = approved_draft(api(), &req, 2, "draft-u2");
    let (run, _) = drive(&model, &first, &req, &Cancel::new()).await;
    assert!(matches!(
        &run.outcome,
        DraftOutcome::Stopped { attempt: 1, reason }
            if **reason == Outcome::Failed { error: AdapterError::Malformed { what: "not_json" } }
    ));
    let rec = &run.attempts[0].record;
    assert_eq!(rec.outcome, OutcomeKind::Failed);
    assert_eq!(rec.usage.input_tokens, Some(700));
    // Output tokens were not reported yet: no figure is made up.
    assert_eq!(rec.usage.output_tokens, None);
    assert!(matches!(rec.cost, Cost::Unknown { .. }), "{:?}", rec.cost);
    assert_eq!(run.outcome.code(), "malformed");
    let mut meter = Meter::default();
    for a in &run.attempts {
        meter.record(a.record.clone());
    }
    assert_eq!(meter.totals().input_tokens, 700);
}

#[tokio::test]
async fn draft_rewind_resets_preview_and_accepts_valid_pack() {
    struct RewindOnce {
        dest: Destination,
        good: String,
    }
    impl Adapter for RewindOnce {
        fn destination(&self) -> &Destination {
            &self.dest
        }
        fn send<'a>(
            &'a self,
            _req: &'a ApprovedRequest,
            out: &'a mut Collector<'_>,
        ) -> BoxFuture<'a, Result<(Usage, StopReason), AdapterError>> {
            let good = self.good.clone();
            Box::pin(async move {
                out.push("{\"broken_abandoned")?;
                out.rewind(0);
                out.push(&good)?;
                Ok((Usage::default(), StopReason::End))
            })
        }
    }
    let req = ohm_request();
    let model = RewindOnce {
        dest: api(),
        good: example(),
    };
    let first = approved_draft(api(), &req, 1, "draft-rewind");
    let (run, ev) = drive(&model, &first, &req, &Cancel::new()).await;
    accepted(&run);
    assert_eq!(run.attempts.len(), 1, "clean retry avoided a repair round");
    assert!(ev.iter().any(|e| matches!(
        &e.body,
        DraftEventBody::Reset { text } if text.is_empty()
    )));
}
