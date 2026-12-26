//! Size of the model request of a fixed conversation, built by crates/tutor. No network.
use atlas_tutor::chat::{ChatRequest, prepare_chat};
use atlas_tutor::consent::Destination;
use atlas_tutor::policy::Activity;
use serde_json::{Value, json};

const ASK: &str = "And why is that so? Show me an example with numbers, please.";
const REPLY: &str = "The **derivative** of $f(x)=x^2$ is $f'(x)=2x$: at $x=3$ the slope is $6$. Move the point a little to the right and the height grows six times as fast as the step.\n\n$$\\lim_{h\\to 0}\\frac{f(x+h)-f(x)}{h}=2x$$\n\n- first the step gets smaller\n- then the quotient settles\n\n";

fn request(turns: usize) -> Value {
    let history: Vec<Value> = (1..turns)
        .flat_map(|_| {
            [
                json!({"role":"learner","text":ASK}),
                json!({"role":"tutor","text":REPLY.repeat(3)}),
            ]
        })
        .collect();
    json!({"request_id":"speed-1","thread_id":"speed-t","topic_title":"Why the sine repeats","mode":"explain",
           "ui_locale":"en","message":ASK,"history":history})
}

/// Characters of the system and the user text at turns 1, 10 and 40.
pub fn sizes() -> Value {
    let mut out = serde_json::Map::new();
    for turns in [1, 10, 40] {
        let req: ChatRequest = serde_json::from_value(request(turns)).expect("chat request shape");
        let to: Destination = serde_json::from_value(
            json!({"provider":"anthropic","endpoint":"https://api.anthropic.com","model":"m"}),
        )
        .expect("destination shape");
        let p = prepare_chat(&req, Activity::Browsing, to).expect("prepare");
        let (s, u) = (
            p.payload().system.chars().count(),
            p.payload().user.chars().count(),
        );
        out.insert(format!("request.turn{turns}.chars"), json!(s + u));
        if turns == 1 {
            out.insert("request.system.chars".into(), json!(s));
        }
    }
    out.into()
}
