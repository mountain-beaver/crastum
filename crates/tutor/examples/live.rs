//! Live provider checks (never part of the gate; run by automation/lib/live_05.sh).
//! One tiny hint request per available adapter. A CLI runs only if it is installed, the
//! Anthropic API only if ANTHROPIC_API_KEY is set (cheapest model, 400 output tokens at
//! most), Ollama only if its server answers on loopback. Every line written is redacted;
//! keys are never printed. Usage: `cargo run -p atlas-tutor --example live -- <out-file> [<one CLI, as claude_cli>]`.

use std::fmt::Write as _;
use std::time::Duration;

use atlas_core::model::Mode;
use atlas_tutor::adapters::{
    Adapter, AnthropicAdapter, Cancel, CliAdapter, CliKind, EventBody, OLLAMA_DEFAULT,
    OllamaAdapter, OpenAiAdapter, Outcome, RunResult, find_in_path, run,
};
use atlas_tutor::consent::{Approval, Destination, Limits, ProviderKind, approve, prepare};
use atlas_tutor::context::{ContextData, Hidden, SceneRef, SkillContext};
use atlas_tutor::meter::Cost;
use atlas_tutor::policy::Activity;
use atlas_tutor::registry::{Registry, SkillId};
use atlas_tutor::secret::{Secret, redact};

const FILE_CANARY: &str = "ATLAS-LIVE-FILE-CANARY-93e1";
/// Cheapest current Anthropic model (meter price table, 2026-12-16).
const ANTHROPIC_MODEL: &str = "claude-haiku-5-5";
const OLLAMA_MODEL: &str = "qwen2.5:7b";

fn ctx(canary_path: &str) -> SkillContext {
    SkillContext {
        data: ContextData {
            // A planted file mention: must never be expanded by a CLI.
            question: format!("Where is the lowest point of the graph? (see @{canary_path})"),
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

fn excerpt(s: &str, n: usize) -> String {
    let one_line: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    one_line.chars().take(n).collect()
}

async fn check(
    name: &str,
    adapter: &dyn Adapter,
    limits: Limits,
    ctx: &SkillContext,
    secrets: &[&Secret],
) -> (String, f64) {
    let d: Destination = adapter.destination().clone();
    let reg = Registry::builtin();
    let p = match prepare(
        &reg,
        &format!("live-{name}"),
        SkillId::Hint,
        Activity::Task(Mode::Guided),
        ctx,
        d.clone(),
        limits,
        None,
    ) {
        Ok(p) => p,
        Err(e) => return (format!("{name}: not run · prepare refused: {e}"), 0.0),
    };
    let approval = Approval {
        digest: p.digest().to_string(),
    };
    let req = approve(p, &approval).expect("approval of its own digest");
    let mut deltas = 0usize;
    let mut text = String::new();
    let mut emit = |e: atlas_tutor::adapters::TutorEvent| {
        if let EventBody::Delta { text: t } = e.body {
            deltas += 1;
            text.push_str(&t);
        }
    };
    let RunResult { outcome, record } = run(adapter, &req, ctx, &Cancel::new(), &mut emit).await;
    let usd = match record.cost {
        Cost::Estimated { usd, .. } => usd,
        _ => 0.0,
    };
    let verdict = match &outcome {
        Outcome::Valid { output } => format!("valid hint, level {}", output.payload["level"]),
        Outcome::Invalid { error } => format!("reply refused by the contract: {error}"),
        other => format!("{other:?}"),
    };
    let leaked = text.contains(FILE_CANARY) || format!("{outcome:?}").contains(FILE_CANARY);
    let mut line = String::new();
    let _ = write!(
        line,
        "{name}: run · {} · model {} · {verdict} · tokens in {:?} out {:?} · cost {} · {} ms · {deltas} streamed pieces · file canary {} · reply: {}",
        d.label(),
        d.model,
        record.usage.input_tokens,
        record.usage.output_tokens,
        serde_json::to_string(&record.cost).unwrap_or_default(),
        record.duration_ms,
        if leaked { "LEAKED" } else { "not read" },
        excerpt(&text, 240),
    );
    (redact(&line, secrets), usd)
}

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() {
    let out_path = std::env::args().nth(1).expect("usage: live <out-file>");
    let only = std::env::args().nth(2);
    let dir = tempfile::tempdir().expect("temp dir");
    let canary = dir.path().join("notes.txt");
    std::fs::write(&canary, FILE_CANARY).expect("canary file");
    let ctx = ctx(&canary.display().to_string());
    let env: Vec<(String, String)> = std::env::vars().collect();
    let live = Limits {
        first_output_ms: 90_000,
        total_ms: 240_000,
        ..Limits::ORDINARY
    };
    let mut lines = vec![format!(
        "# Atlas stage 05 live provider checks · {} · skill hint · prompt about 1.5k tokens, at most {} output tokens",
        std::env::var("LIVE_DATE").unwrap_or_else(|_| "date unknown".into()),
        live.max_output_tokens
    )];
    let mut total = 0.0;

    // Anthropic API: only with a key in the environment.
    match std::env::var("ANTHROPIC_API_KEY")
        .ok()
        .filter(|k| !k.trim().is_empty())
    {
        None => lines.push("anthropic: not run · no ANTHROPIC_API_KEY in the environment".into()),
        Some(k) => {
            let key = Secret::new(k);
            let d = Destination {
                provider: ProviderKind::Anthropic,
                endpoint: "https://api.anthropic.com".into(),
                model: ANTHROPIC_MODEL.into(),
                args: Vec::new(),
                effort: None,
            };
            let a = AnthropicAdapter::new(d, Some(key.clone())).expect("destination");
            let (l, usd) = check("anthropic", &a, live, &ctx, &[&key]).await;
            lines.push(l);
            total += usd;
        }
    }

    // Ollama, and the OpenAI-compatible adapter against Ollama's /v1 endpoint.
    let up = reqwest_free_probe("127.0.0.1:11434").await;
    if up {
        let d = Destination {
            provider: ProviderKind::Ollama,
            endpoint: OLLAMA_DEFAULT.into(),
            model: OLLAMA_MODEL.into(),
            args: Vec::new(),
            effort: None,
        };
        let slow = Limits {
            first_output_ms: 180_000,
            total_ms: 420_000,
            ..live
        };
        let a = OllamaAdapter::new(d).expect("destination");
        lines.push(check("ollama", &a, slow, &ctx, &[]).await.0);
        let d = Destination {
            provider: ProviderKind::OpenAiCompatible,
            endpoint: format!("{OLLAMA_DEFAULT}/v1"),
            model: OLLAMA_MODEL.into(),
            args: Vec::new(),
            effort: None,
        };
        let a = OpenAiAdapter::new(d, None).expect("destination");
        let (l, _) = check("openai_compatible", &a, slow, &ctx, &[]).await;
        lines.push(format!("{l} · against Ollama's OpenAI-compatible endpoint on loopback, no remote endpoint or key configured"));
    } else {
        lines.push("ollama: not run · no server on 127.0.0.1:11434".into());
        lines.push(
            "openai_compatible: not run · no endpoint or key configured, and no local Ollama"
                .into(),
        );
    }

    for (name, kind) in [
        ("claude_cli", CliKind::Claude),
        ("gemini_cli", CliKind::Gemini),
        ("codex_cli", CliKind::Codex),
        ("opencode_cli", CliKind::OpenCode),
    ] {
        if only.as_ref().is_some_and(|o| o != name) {
            continue;
        }
        let program = kind.program().unwrap_or(name);
        match find_in_path(program, &env) {
            None => lines.push(format!(
                "{name}: not run · `{program}` is not installed (command -v finds nothing)"
            )),
            Some(bin) => {
                let model = match kind {
                    CliKind::Claude => "haiku",
                    CliKind::OpenCode => "opencode-go/deepseek-v4.1-flash",
                    _ => "",
                };
                let d = Destination {
                    provider: kind.provider(),
                    endpoint: bin.display().to_string(),
                    model: model.into(),
                    args: Vec::new(),
                    effort: None,
                };
                let a = CliAdapter::new(kind, d).expect("destination");
                lines.push(check(name, &a, live, &ctx, &[]).await.0);
            }
        }
    }
    lines.push(format!("total_known_cost_usd: {total:.6}"));
    let body = lines.join("\n") + "\n";
    std::fs::write(&out_path, &body).expect("write record");
    print!("{body}");
}

/// Whether something listens on `addr` (plain TCP connect, no request sent).
async fn reqwest_free_probe(addr: &str) -> bool {
    matches!(
        tokio::time::timeout(Duration::from_secs(2), tokio::net::TcpStream::connect(addr)).await,
        Ok(Ok(_))
    )
}
