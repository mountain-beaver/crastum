//! Shared helpers: a scripted local HTTP fixture server, a hint request, a run helper.
//! Every error text and meter line a test sees is printed, so the gate's leak scan reads
//! them from the test log.
#![allow(dead_code)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use atlas_core::model::Mode;
use atlas_tutor::adapters::{Adapter, Cancel, RunResult, TutorEvent, run};
use atlas_tutor::consent::{
    Approval, ApprovedRequest, Destination, Limits, ProviderKind, approve, prepare,
};
use atlas_tutor::context::{ContextData, Hidden, SceneRef, SkillContext};
use atlas_tutor::policy::Activity;
use atlas_tutor::registry::{Registry, SkillId};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// Planted key: must never appear in an error, a log line or a record.
pub const CANARY_KEY: &str = "ATLAS-CANARY-KEY-7f3a9c";
/// Planted parent environment value.
pub const CANARY_ENV: &str = "ATLAS-CANARY-ENV-51d0e2";
/// Planted stderr text of a failing CLI.
pub const CANARY_STDERR: &str = "ATLAS-CANARY-STDERR-c4b8";

/// A valid hint reply for [`hint_ctx`]; contains a multi-byte character (U+2212).
pub const HINT_REPLY: &str = r#"{"type":"hint","payload":{"level":"attention","text":"Is the lowest point above or below the axis − look at h first."},"references":["task-1"]}"#;

/// The hint request context: vertex form, no hints shown yet.
pub fn hint_ctx() -> SkillContext {
    SkillContext {
        data: ContextData {
            question: "Where is the lowest point?".into(),
            references: vec!["task-1".into()],
            scene: Some(SceneRef {
                kind: "vertex_form".into(),
                values: vec![2, 2, 0],
            }),
            ..ContextData::default()
        },
        hidden: Hidden {
            answers: vec!["(2, 0)".into()],
            ..Hidden::default()
        },
    }
}

/// Prepares and approves a hint request for `dest`.
pub fn approved(dest: Destination, limits: Limits, id: &str) -> ApprovedRequest {
    let r = Registry::builtin();
    let p = prepare(
        &r,
        id,
        SkillId::Hint,
        Activity::Task(Mode::Guided),
        &hint_ctx(),
        dest,
        limits,
        None,
    )
    .expect("prepare");
    let a = Approval {
        digest: p.digest().to_string(),
    };
    approve(p, &a).expect("approve")
}

/// A destination of `provider` at `endpoint`.
pub fn dest(provider: ProviderKind, endpoint: &str, model: &str) -> Destination {
    Destination {
        provider,
        endpoint: endpoint.into(),
        model: model.into(),
        args: Vec::new(),
        effort: None,
    }
}

/// Runs and collects every event; prints the outcome and the meter line.
pub async fn run_collect(
    adapter: &dyn Adapter,
    req: &ApprovedRequest,
    cancel: &Cancel,
) -> (RunResult, Vec<TutorEvent>) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = events.clone();
    let mut emit = move |e: TutorEvent| sink.lock().unwrap().push(e);
    let result = run(adapter, req, &hint_ctx(), cancel, &mut emit).await;
    let line = serde_json::to_string(&result.record).unwrap();
    println!("outcome: {:?}", result.outcome);
    println!("meter: {line}");
    if let atlas_tutor::adapters::Outcome::Failed { error } = &result.outcome {
        println!("error: {error}");
    }
    let ev = events.lock().unwrap().clone();
    (result, ev)
}

/// Asserts that nothing printable of a run contains `needle`.
pub fn assert_clean(result: &RunResult, events: &[TutorEvent], needle: &str) {
    let all = format!(
        "{:?} {} {} {:?}",
        result.outcome,
        serde_json::to_string(&result.record).unwrap(),
        serde_json::to_string(&result.outcome).unwrap(),
        events
    );
    assert!(!all.contains(needle), "secret leaked");
}

/// One step of a scripted response.
#[derive(Clone, Debug)]
pub enum Step {
    /// Write these bytes and flush.
    Bytes(Vec<u8>),
    /// Wait.
    Sleep(u64),
}

/// Text bytes.
pub fn b(s: &str) -> Step {
    Step::Bytes(s.as_bytes().to_vec())
}

/// A captured request.
#[derive(Clone, Debug, Default)]
pub struct Captured {
    /// Request line.
    pub line: String,
    /// Headers, names lowercased.
    pub headers: Vec<(String, String)>,
    /// Body.
    pub body: String,
}

impl Captured {
    /// A header value.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

/// A scripted HTTP/1.1 server on 127.0.0.1: every connection gets the same status line,
/// headers and body steps, then the connection closes.
pub struct Fixture {
    /// `http://127.0.0.1:port`.
    pub url: String,
    /// Requests received.
    pub requests: Arc<Mutex<Vec<Captured>>>,
}

/// Starts a fixture server.
pub async fn serve(
    status: &str,
    extra_headers: &[(&str, &str)],
    content_type: &str,
    steps: Vec<Step>,
) -> Fixture {
    serve_each(status, extra_headers, content_type, vec![steps]).await
}

/// Starts a fixture server whose n-th connection gets `scripts[n]` (the last script
/// repeats): a model that answers each request of a repair loop differently.
pub async fn serve_each(
    status: &str,
    extra_headers: &[(&str, &str)],
    content_type: &str,
    scripts: Vec<Vec<Step>>,
) -> Fixture {
    let served = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let requests = Arc::new(Mutex::new(Vec::new()));
    let reqs = requests.clone();
    let mut head =
        format!("HTTP/1.1 {status}\r\ncontent-type: {content_type}\r\nconnection: close\r\n");
    for (k, v) in extra_headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                return;
            };
            let reqs = reqs.clone();
            let head = head.clone();
            let n = served.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let steps = scripts[n.min(scripts.len() - 1)].clone();
            tokio::spawn(async move {
                let mut buf = Vec::new();
                let mut tmp = [0u8; 4096];
                let header_end = loop {
                    let n = sock.read(&mut tmp).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    buf.extend_from_slice(&tmp[..n]);
                    if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        break i + 4;
                    }
                };
                let text = String::from_utf8_lossy(&buf[..header_end]).to_string();
                let mut lines = text.split("\r\n");
                let line = lines.next().unwrap_or("").to_string();
                let headers: Vec<(String, String)> = lines
                    .filter_map(|l| l.split_once(':'))
                    .map(|(k, v)| (k.trim().to_lowercase(), v.trim().to_string()))
                    .collect();
                let len: usize = headers
                    .iter()
                    .find(|(k, _)| k == "content-length")
                    .and_then(|(_, v)| v.parse().ok())
                    .unwrap_or(0);
                while buf.len() < header_end + len {
                    let n = sock.read(&mut tmp).await.unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    buf.extend_from_slice(&tmp[..n]);
                }
                let body = String::from_utf8_lossy(&buf[header_end..]).to_string();
                reqs.lock().unwrap().push(Captured {
                    line,
                    headers,
                    body,
                });
                if sock.write_all(head.as_bytes()).await.is_err() {
                    return;
                }
                let _ = sock.flush().await;
                for s in steps {
                    match s {
                        Step::Bytes(bytes) => {
                            if sock.write_all(&bytes).await.is_err() {
                                return;
                            }
                            let _ = sock.flush().await;
                        }
                        Step::Sleep(ms) => tokio::time::sleep(Duration::from_millis(ms)).await,
                    }
                }
                let _ = sock.shutdown().await;
            });
        }
    });
    Fixture { url, requests }
}

/// Anthropic SSE event text.
pub fn sse(event: &str, data: &str) -> String {
    format!("event: {event}\ndata: {data}\n\n")
}

/// Splits `text` into SSE `content_block_delta` events of `n` characters each.
pub fn anthropic_deltas(text: &str, n: usize) -> Vec<Step> {
    let chars: Vec<char> = text.chars().collect();
    chars
        .chunks(n)
        .map(|c| {
            let piece: String = c.iter().collect();
            let data = serde_json::json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":piece}});
            b(&sse("content_block_delta", &data.to_string()))
        })
        .collect()
}

/// A complete Anthropic stream for `text` with `stop_reason`.
pub fn anthropic_stream(id: &str, text: &str, stop: &str) -> Vec<Step> {
    let mut steps = vec![
        b(&sse(
            "message_start",
            &format!(
                r#"{{"type":"message_start","message":{{"id":"{id}","type":"message","role":"assistant","model":"m","usage":{{"input_tokens":321,"output_tokens":1,"cache_read_input_tokens":0}}}}}}"#
            ),
        )),
        b(&sse("ping", r#"{"type":"ping"}"#)),
    ];
    steps.extend(anthropic_deltas(text, 7));
    steps.push(b(&sse("message_delta", &format!(r#"{{"type":"message_delta","delta":{{"stop_reason":"{stop}"}},"usage":{{"output_tokens":42}}}}"#))));
    steps.push(b(&sse("message_stop", r#"{"type":"message_stop"}"#)));
    steps
}
