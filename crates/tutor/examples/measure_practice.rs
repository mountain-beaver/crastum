//! Live tasks for many conversations, one JSON line each, for `automation/practice/measure.py`
//! (never part of a gate). Reads requests as JSON lines from stdin:
//! `{"id", "model", "title", "turns": [["learner", "..."]], "count"}`.

use std::io::BufRead;
use std::sync::Arc;

use atlas_tutor::adapters::{Cancel, CliAdapter, CliKind, find_in_path, practice_run};
use atlas_tutor::chat::{ChatHistoryTurn, ChatRole};
use atlas_tutor::consent::{Approval, Destination, ProviderKind, approve};
use atlas_tutor::policy::Activity;
use atlas_tutor::practice::{
    PracticeRequest, earlier_questions, prepare_practice, unchecked_points,
};
use serde_json::{Value, json};

/// Requests sent at the same time.
const AT_ONCE: usize = 12;

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

async fn one(program: Arc<String>, line: Value) -> Value {
    let id = text(&line["id"]);
    let dest = Destination {
        provider: ProviderKind::ClaudeCli,
        endpoint: program.to_string(),
        model: text(&line["model"]),
        args: Vec::new(),
        effort: None,
    };
    let adapter = CliAdapter::new(CliKind::Claude, dest.clone()).expect("a valid destination");
    let turns = line["turns"].as_array().into_iter().flatten();
    let req = PracticeRequest {
        thread_id: "t-measure".into(),
        pack_id: format!("gen.{id}"),
        topic_title: text(&line["title"]),
        count: line["count"].as_u64().map_or(3, |n| n as u8),
        turns: turns
            .map(|t| ChatHistoryTurn {
                role: if t[0] == "tutor" {
                    ChatRole::Tutor
                } else {
                    ChatRole::Learner
                },
                text: text(&t[1]),
            })
            .collect(),
        ask: None,
        unchecked: unchecked_points(line["unchecked"].as_array().into_iter().flatten().map(text)),
        earlier: earlier_questions(line["earlier"].as_array().into_iter().flatten().map(text)),
        missed: serde_json::from_value(line["missed"].clone()).unwrap_or_default(),
    };
    let prepared = prepare_practice(&id, Activity::Browsing, &req, dest).expect("a valid request");
    let digest = prepared.digest().to_string();
    let first = approve(prepared, &Approval { digest }).expect("approval of its own digest");
    let run = practice_run(&adapter, &first, &req, &Cancel::new()).await;
    let attempts: Vec<Value> = run
        .attempts
        .iter()
        .map(|a| {
            let codes: Vec<Value> = a.problems.iter().map(|p| json!([p.code, p.path])).collect();
            json!({"ms": a.record.duration_ms, "problems": codes})
        })
        .collect();
    let pack = run.value.as_ref().and_then(|p| p.pack.as_ref());
    json!({
        "id": id,
        "model": line["model"],
        "code": run.code,
        "attempts": attempts,
        "steps": run.value.as_ref().map(|p| json!(p.steps)),
        "takeaways": run.value.as_ref().map(|p| json!(p.takeaways)),
        "pack": pack.and_then(|p| serde_json::from_str::<Value>(&p.canonical_json).ok()),
    })
}

#[tokio::main]
async fn main() {
    let env: Vec<(String, String)> = std::env::vars().collect();
    let Some(program) = find_in_path("claude", &env) else {
        eprintln!("claude: not installed");
        return;
    };
    let program = Arc::new(program.display().to_string());
    let mut lines = std::io::stdin()
        .lock()
        .lines()
        .map_while(Result::ok)
        .filter_map(|l| serde_json::from_str::<Value>(&l).ok())
        .collect::<Vec<_>>()
        .into_iter();
    let mut running = tokio::task::JoinSet::new();
    loop {
        while running.len() < AT_ONCE
            && let Some(line) = lines.next()
        {
            running.spawn(one(program.clone(), line));
        }
        match running.join_next().await {
            Some(Ok(done)) => println!("{done}"),
            Some(Err(e)) => eprintln!("lost: {e}"),
            None => break,
        }
    }
}
