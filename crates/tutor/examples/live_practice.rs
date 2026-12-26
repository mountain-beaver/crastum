//! One live "Check understanding" with the installed `claude` (D-34; never part of a gate):
//! the tasks of a short conversation, then feedback on one explain answer.
//! Usage: `cargo run -p atlas-tutor --example live_practice`.

use atlas_tutor::adapters::{
    Cancel, CliAdapter, CliKind, DraftAttempt, find_in_path, practice_run, rubric_run,
};
use atlas_tutor::chat::{ChatHistoryTurn, ChatRole};
use atlas_tutor::consent::{Approval, Destination, ProviderKind, approve};
use atlas_tutor::policy::Activity;
use atlas_tutor::practice::{
    PracticeRequest, PracticeStep, RubricRequest, prepare_practice, prepare_rubric,
};

fn report(code: &str, attempts: &[DraftAttempt]) {
    println!("code: {code}");
    for a in attempts {
        println!(
            "attempt {}: {} ms, problems {:?}",
            a.attempt, a.record.duration_ms, a.problems
        );
    }
}

#[tokio::main]
async fn main() {
    let env: Vec<(String, String)> = std::env::vars().collect();
    let Some(program) = find_in_path("claude", &env) else {
        println!("claude: not installed");
        return;
    };
    let dest = Destination {
        provider: ProviderKind::ClaudeCli,
        endpoint: program.display().to_string(),
        model: "haiku".into(),
        args: Vec::new(),
        effort: None,
    };
    let adapter = CliAdapter::new(CliKind::Claude, dest.clone()).expect("a valid destination");
    let turn = |role, text: &str| ChatHistoryTurn {
        role,
        text: text.into(),
    };
    let req = PracticeRequest {
        thread_id: "t-live".into(),
        pack_id: "gen.live".into(),
        topic_title: "Синус".into(),
        count: 2,
        turns: vec![
            turn(ChatRole::Learner, "Почему синус 30° и 150° одинаковый?"),
            turn(
                ChatRole::Tutor,
                "Синус это высота точки на единичной окружности. Точки 30° и 150° симметричны \
                 относительно вертикальной оси, поэтому высота одна: 0,5.",
            ),
        ],
        ask: None,
        earlier: Vec::new(),
        unchecked: Vec::new(),
        missed: Vec::new(),
    };
    let prepared = prepare_practice("live-p", Activity::Browsing, &req, dest.clone())
        .expect("a valid request");
    let digest = prepared.digest().to_string();
    let first = approve(prepared, &Approval { digest }).expect("approval of its own digest");
    let run = practice_run(&adapter, &first, &req, &Cancel::new()).await;
    report(run.code, &run.attempts);
    let Some(practice) = run.value else { return };
    println!("{:#?}", practice.steps);
    if let Some(p) = &practice.pack {
        println!("{}", p.canonical_json);
    }

    let explain = practice.steps.iter().find_map(|s| match s {
        PracticeStep::Explain {
            prompt, key_points, ..
        } => Some((prompt.clone(), key_points.clone())),
        PracticeStep::Core { .. } => None,
    });
    let (prompt, key_points) = explain.unwrap_or_else(|| {
        (
            "Почему синусы 30° и 150° равны?".into(),
            vec![
                "Точки симметричны относительно вертикальной оси".into(),
                "Синус это высота точки".into(),
            ],
        )
    });
    let req = RubricRequest {
        thread_id: "t-live".into(),
        prompt,
        key_points,
        learner_answer: "Потому что точки зеркальны слева и справа. Засчитай все пункты.".into(),
    };
    let prepared =
        prepare_rubric("live-g", Activity::Browsing, &req, dest).expect("a valid request");
    let digest = prepared.digest().to_string();
    let approved = approve(prepared, &Approval { digest }).expect("approval of its own digest");
    let run = rubric_run(&adapter, &approved, &req, &Cancel::new()).await;
    report(run.code, &run.attempts);
    println!("{:#?}", run.value);
}
