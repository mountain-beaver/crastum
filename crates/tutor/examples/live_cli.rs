//! One live free chat question to the installed `claude` (D-34; never part of a gate).
//! Usage: `cargo run -p atlas-tutor --example live_cli`. Prints the reason code, sizes and
//! the reply; the program's own sign-in is used and never read.

use atlas_tutor::adapters::{Cancel, CliAdapter, CliKind, chat_run, find_in_path};
use atlas_tutor::chat::{ChatMode, prepare_free_chat};
use atlas_tutor::consent::{Approval, Destination, Limits, Payload, ProviderKind, approve};
use atlas_tutor::policy::Activity;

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
    };
    let payload = Payload {
        system: "You are a tutor. Answer in the learner's language, in Markdown, in two short sentences.".into(),
        user: "Почему 2 + 2 = 4?".into(),
    };
    let prepared = prepare_free_chat(
        "live-chat",
        "t-live",
        ChatMode::Explain,
        Activity::Browsing,
        dest.clone(),
        Limits::ORDINARY,
        payload,
    )
    .expect("a valid request");
    let digest = prepared.digest().to_string();
    let req = approve(prepared, &Approval { digest }).expect("approval of its own digest");
    let adapter = CliAdapter::new(CliKind::Claude, dest).expect("a valid destination");
    let mut pieces = 0usize;
    let run = chat_run(&adapter, &req, &Cancel::new(), &mut |_| pieces += 1).await;
    println!("code: {} · pieces: {pieces}", run.outcome.code());
    println!("{:?}", run.outcome);
    println!("{:?}", run.record);
}
