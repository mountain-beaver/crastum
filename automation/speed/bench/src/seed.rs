//! A synthetic learner year, made through the store's own API with a fixed clock, so that
//! two runs of the same code count the same.
use crate::ops::{NOW, PACKS, packs};
use atlas_core::model::{Mode, UtcMillis};
use atlas_core::schedule::ReviewKind;
use atlas_store::*;
use serde_json::{Value, json};
use std::path::Path;

const DAY: i64 = 86_400_000;
const START: i64 = NOW.0 - 366 * DAY;
const TOPICS: usize = 300;
const MESSAGES: usize = 12;
const SESSIONS: usize = 600;
const REVIEWS: usize = 2000;
const REPLY: &str = "The **derivative** of $f(x)=x^2$ is $f'(x)=2x$: at $x=3$ the slope is $6$.\n\n$$\\lim_{h\\to 0}\\frac{f(x+h)-f(x)}{h}=2x$$\n\n- first the step gets smaller\n- then the quotient settles\n\n";

/// (pack, task, right answer, wrong answer) of the tasks with a plain answer.
type Task = (String, String, Value, Value);

fn answers(a: &Value) -> Option<(Value, Value)> {
    Some(match a["kind"].as_str()? {
        "choice" => {
            let right = a["correct"].clone();
            let keys = a["options"].as_array()?.iter().map(|o| {
                if o.is_object() {
                    o["key"].clone()
                } else {
                    o.clone()
                }
            });
            let wrong = keys.into_iter().find(|o| *o != right);
            (
                json!({"kind":"choice","key":right}),
                json!({"kind":"choice","key":wrong}),
            )
        }
        "integer" => (
            json!({"kind":"integer","value":a["value"]}),
            json!({"kind":"integer","value":a["value"].as_i64()? + 3}),
        ),
        "boolean" => (
            json!({"kind":"boolean","value":a["value"]}),
            json!({"kind":"boolean","value":!a["value"].as_bool()?}),
        ),
        _ => return None,
    })
}

fn tasks() -> Vec<Task> {
    let mut out = vec![];
    for text in PACKS {
        let pack: Value = serde_json::from_str(text).unwrap();
        for task in pack["tasks"].as_array().unwrap() {
            if let Some((right, wrong)) = answers(&task["answer"]) {
                out.push((
                    pack["id"].as_str().unwrap().into(),
                    task["id"].as_str().unwrap().into(),
                    right,
                    wrong,
                ));
            }
        }
    }
    out
}

fn topic_of(pack: &str) -> &str {
    pack.trim_start_matches("atlas.")
}

/// The learner's own topics with their conversations.
fn own_topics(s: &mut Store) {
    for i in 0..TOPICS {
        let at = START + i as i64 * (364 * DAY) / TOPICS as i64;
        let id = format!("own-{i}");
        let title = format!("Why does thing number {i} work");
        s.thread_create(
            &NewThread {
                id: id.clone(),
                subject: "mine".into(),
                title,
                kind: ThreadKind::Own,
                topic: None,
            },
            UtcMillis(at),
        )
        .unwrap();
        for m in 0..MESSAGES {
            let learner = m % 2 == 0;
            s.message_append(
                &NewMessage {
                    id: format!("c{i}-{m}"),
                    thread_id: id.clone(),
                    kind: if learner {
                        MessageKind::Learner
                    } else {
                        MessageKind::Tutor
                    },
                    body: if learner {
                        "And why is that so? Show me an example.".into()
                    } else {
                        REPLY.repeat(5)
                    },
                    attachment: Some(json!({"mode":"explain","model_label":"x","visuals":[]})),
                    status: MessageStatus::Complete,
                },
                UtcMillis(at + m as i64 * 60_000),
            )
            .unwrap();
        }
        if i % 5 == 0 {
            s.note_save(
                &Note {
                    id: format!("n-{id}"),
                    topic: None,
                    thread_id: Some(id.clone()),
                    body: REPLY.into(),
                    updated_utc: at,
                },
                UtcMillis(at),
            )
            .unwrap();
        }
    }
}

fn lesson_threads(s: &mut Store) {
    for (n, p) in packs().iter().enumerate() {
        let topic = topic_of(p.id().as_str()).to_owned();
        let thread = NewThread {
            id: format!("t-{topic}"),
            subject: "math".into(),
            title: topic.clone(),
            kind: ThreadKind::Lesson,
            topic: Some(topic),
        };
        s.thread_create(&thread, UtcMillis(START + n as i64))
            .unwrap();
    }
}

fn answered(v: &Value) -> atlas_core::answer::Answer {
    serde_json::from_value(v.clone()).unwrap()
}

/// Task sessions, then spaced reviews. A task the store refuses is skipped.
fn history(s: &mut Store) {
    let ts = tasks();
    for i in 0..SESSIONS {
        let (pack, task, right, wrong) = &ts[i % ts.len()];
        let at = START + i as i64 * (300 * DAY) / SESSIONS as i64;
        let id = format!("s-{i}");
        let thread = format!("t-{}", topic_of(pack));
        if s.session_begin(
            &thread,
            &id,
            (pack, 1),
            task,
            Mode::Guided,
            7,
            UtcMillis(at),
        )
        .is_err()
        {
            continue;
        }
        if i % 3 == 0 {
            let _ = s.attempt_submit(
                &id,
                &format!("e-{i}-0"),
                answered(wrong),
                UtcMillis(at + 1000),
            );
        }
        let _ = s.attempt_submit(
            &id,
            &format!("e-{i}-1"),
            answered(right),
            UtcMillis(at + 2000),
        );
    }
    for i in 0..REVIEWS {
        let (pack, task, right, wrong) = &ts[(i * 7) % ts.len()];
        let at = START + 300 * DAY + i as i64 * (64 * DAY) / REVIEWS as i64;
        let answer = answered(if i % 4 == 0 { wrong } else { right });
        let request = ReviewAnswerRequest {
            pack_id: pack.clone(),
            pack_rev: 1,
            task_id: task.clone(),
            kind: ReviewKind::Review,
            client_event: format!("r-{i}"),
            answer,
            evidence: None,
            variant: 0,
        };
        let _ = s.review_answer(request, UtcMillis(at));
    }
}

pub fn year(dir: &Path) -> Value {
    std::fs::create_dir_all(dir).unwrap();
    let mut s = Store::open(dir, UtcMillis(START)).unwrap();
    s.register_builtin_packs(&packs(), UtcMillis(START))
        .unwrap();
    own_topics(&mut s);
    lesson_threads(&mut s);
    history(&mut s);
    serde_json::to_value(s.status().unwrap()).unwrap()
}
