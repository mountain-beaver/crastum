//! Stage 05b live check (never part of the gate; run by automation/lib/live_05b.sh): one
//! "Teach me X" draft with the repair loop on the local Ollama server only (D-35, free,
//! loopback). No paid API, no CLI. Writes a one-line record and, when valid, the pack.
//! Usage: `cargo run -p atlas-tutor --example draft_live -- <record-file> <pack-file>`.

use std::fmt::Write as _;
use std::time::Instant;

use atlas_tutor::adapters::{
    Cancel, DraftEvent, DraftEventBody, DraftOutcome, OLLAMA_DEFAULT, OllamaAdapter, draft_pack,
};
use atlas_tutor::consent::{Approval, Destination, ProviderKind, approve};
use atlas_tutor::generate::{
    DEFAULT_REPAIRS, DRAFT_LIMITS, DraftRequest, Level, PROMPT_VERSION, prepare_draft,
};
use atlas_tutor::policy::Activity;

const MODEL: &str = "qwen2.5:7b";
const TOPIC: &str = "Pythagorean theorem";

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (record_path, pack_path) = (&args[1], &args[2]);
    let date = std::env::var("LIVE_DATE").unwrap_or_default();
    let mut out = format!(
        "# Atlas stage 05b live check · {date} · topic \"{TOPIC}\" · prompt {PROMPT_VERSION} · repairs granted {DEFAULT_REPAIRS} · limits {}s total, {} output tokens per attempt\n",
        DRAFT_LIMITS.total_ms / 1000,
        DRAFT_LIMITS.max_output_tokens
    );
    let req = DraftRequest {
        pack_id: "gen.pythagoras".into(),
        locale: "en".into(),
        topic: TOPIC.into(),
        goal: "Find a missing side of a right triangle.".into(),
        level: Level::Beginner,
        source: None,
    };
    let dest = Destination {
        provider: ProviderKind::Ollama,
        endpoint: OLLAMA_DEFAULT.into(),
        model: MODEL.into(),
        args: Vec::new(),
        effort: None,
    };
    let reachable = ollama_listening().await;
    if !reachable {
        out.push_str("ollama_qwen2.5_7b: not run · no Ollama server on 127.0.0.1:11434\n");
        out.push_str("total_known_cost_usd: 0\n");
        std::fs::write(record_path, out).unwrap();
        return;
    }
    let adapter = OllamaAdapter::new(dest.clone()).unwrap();
    let prepared = prepare_draft(
        "live-05b-pythagoras",
        Activity::Browsing,
        &req,
        dest,
        DRAFT_LIMITS,
        DEFAULT_REPAIRS,
    )
    .unwrap();
    let digest = prepared.digest().to_string();
    let first = approve(prepared, &Approval { digest }).unwrap();
    let started = Instant::now();
    let mut emit = |e: DraftEvent| {
        if let DraftEventBody::AttemptStart { attempt, preview } = &e.body {
            eprintln!(
                "attempt {attempt}: sending {} + {} bytes",
                preview.system.len(),
                preview.user.len()
            );
        }
        if let DraftEventBody::AttemptEnd {
            attempt,
            valid,
            problems,
        } = &e.body
        {
            eprintln!(
                "attempt {attempt}: valid {valid}, {} problem(s)",
                problems.len()
            );
        }
    };
    let run = draft_pack(&adapter, &first, &req, &Cancel::new(), &mut emit).await;
    let verdict = match &run.outcome {
        DraftOutcome::Accepted { .. } => "valid",
        DraftOutcome::Invalid { .. } => "invalid",
        DraftOutcome::Stopped { .. } => "stopped",
    };
    let mut line = format!(
        "ollama_qwen2.5_7b: run · {verdict} · attempts {} · {} s",
        run.attempts.len(),
        started.elapsed().as_secs()
    );
    for a in &run.attempts {
        let codes: Vec<String> = a
            .problems
            .iter()
            .take(12)
            .map(|p| format!("{} {}", p.code, p.path))
            .collect();
        let _ = write!(
            line,
            " · attempt {}: {:?}, tokens in {:?} out {:?}, {} ms, problems [{}]{}",
            a.attempt,
            a.record.outcome,
            a.record.usage.input_tokens,
            a.record.usage.output_tokens,
            a.record.duration_ms,
            codes.join("; "),
            if a.problems.len() > 12 {
                format!(" and {} more", a.problems.len() - 12)
            } else {
                String::new()
            }
        );
    }
    match &run.outcome {
        DraftOutcome::Accepted { pack } => {
            let _ = write!(
                line,
                " · pack {} rev {} digest {} · {} tasks · generated {}",
                pack.record.pack_id,
                pack.record.rev,
                pack.record.digest,
                pack.pack.tasks().len(),
                pack.record.generated
            );
            std::fs::write(pack_path, &pack.canonical_json).unwrap();
        }
        DraftOutcome::Stopped { reason, .. } => {
            let _ = write!(
                line,
                " · stopped: {}",
                serde_json::to_string(reason).unwrap()
            );
        }
        DraftOutcome::Invalid { .. } => {}
    }
    out.push_str(&line);
    out.push('\n');
    out.push_str("total_known_cost_usd: 0\n");
    std::fs::write(record_path, out).unwrap();
}

/// Whether something listens on the Ollama port (a plain TCP connect, nothing sent).
async fn ollama_listening() -> bool {
    tokio::net::TcpStream::connect("127.0.0.1:11434")
        .await
        .is_ok()
}
