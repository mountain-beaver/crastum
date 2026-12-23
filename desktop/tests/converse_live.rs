//! Live check of the Studio conversation (stage MVP, D-35) on the local Ollama. Built only
//! with the `live-checks` feature, never by the gate.

mod common;

use common::fixture_host::Host;
use common::*;
use serde_json::{Value, json};

fn message(id: &str, text: &str) -> Value {
    json!({"request_id": id, "request": {
        "topic": "sine", "angle": 150, "lens": "compare",
        "history": [{"who": "learner", "text": "I thought sin 150° was negative"}, {"who": "tutor", "text": "What made you pick a minus sign?"}],
        "message": text}})
}

fn ask(h: &Host, id: &str, text: &str) -> Value {
    ok(h, "converse_ask", message(id, text))
}

fn run(h: &Host, id: &str, digest: &Value, scope: &str) -> Value {
    ok(
        h,
        "converse_run",
        json!({"request_id": id, "digest": digest, "scope": scope}),
    )
}

/// Live (D-35): the local Ollama with qwen2.5:7b answers three learner questions through the
/// real conversation path. Run by hand, never by the gate: the target
/// needs the `live-checks` feature, which the gate does not enable. Prints the
/// outcome codes, problem codes and timings only: never the texts.
#[test]
fn live_ollama_conversation() {
    let h = host(&temp_dir("converse-live"));
    bind_ollama(&h, "http://127.0.0.1:11434");
    let questions = [
        "I dragged the cabin to 150 degrees. It's on the left, so isn't the sine negative?",
        "Why do 30 and 150 degrees have the same height?",
        "What is the sine of 210 degrees and why?",
    ];
    let mut valid = 0;
    for (i, q) in questions.iter().enumerate() {
        let id = format!("live-{i}");
        let r = ask(&h, &id, q);
        assert_eq!(r["route"], "consent", "the model is bound");
        let started = std::time::Instant::now();
        let out = run(&h, &id, &r["preview"]["digest"], "once");
        let code = out["outcome"]["code"].as_str().unwrap_or("?").to_owned();
        let problems: Vec<String> = out["outcome"]["problems"]
            .as_array()
            .map(|p| {
                p.iter()
                    .filter_map(|x| x["code"].as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let picture = out["outcome"]["reply"]["picture"].is_object();
        let chars = out["outcome"]["reply"]["text"]
            .as_str()
            .map_or(0, |t| t.chars().count());
        println!(
            "live question {i}: outcome {code} problems {problems:?} picture {picture} reply_chars {chars} wall {:.1}s",
            started.elapsed().as_secs_f32()
        );
        if code == "valid" {
            valid += 1;
        }
        // Reading the replies by eye (never in the gate or the record): LIVE_SHOW=1.
        if std::env::var_os("LIVE_SHOW").is_some() {
            println!("show {i}: {}", out["outcome"]["reply"]);
        }
    }
    println!(
        "live summary: {valid} of {} replies passed the contract",
        questions.len()
    );
}
