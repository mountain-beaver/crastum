//! D-117: marks of linked meaning stay in the explanation shown after the answer and are
//! removed everywhere else in a model-written check task, before any other check.

use atlas_tutor::chat::{ChatHistoryTurn, ChatRole};
use atlas_tutor::generate::check_reply;
use atlas_tutor::practice::*;
use serde_json::{Value, json};

#[path = "common/drafts.rs"]
mod drafts;
use drafts::*;

fn request() -> PracticeRequest {
    PracticeRequest {
        thread_id: "thread-1".into(),
        pack_id: "practice-1".into(),
        topic_title: "Articles".into(),
        count: 3,
        turns: vec![ChatHistoryTurn {
            role: ChatRole::Learner,
            text: "Which article is it?".into(),
        }],
        ask: None,
        earlier: Vec::new(),
        unchecked: Vec::new(),
        missed: Vec::new(),
    }
}

fn reply(hint: &str, right: &str) -> String {
    json!({"title": "[[1:Articles]]", "locale": "en", "tasks": [
        {"kind": "core", "id": "a", "title": "[[1:The article]]",
         "prompt": "Choose the article of [[m:Tisch]].", "hint": hint,
         "answer": {"kind": "choice", "correct": "a",
                    "options": [{"key": "a", "text": right}, {"key": "b", "text": "[[f:die]]"}]},
         "misconceptions": [{"tag": "m", "answers": ["b"],
             "repair": "[[1:one]] [[2:two]] [[3:three]] and [[m:der Tisch]]"}]},
        {"kind": "core", "id": "b", "title": "Sum", "prompt": "What is $\\hl{1}{1}+\\hl{2}{2}$?",
         "hint": "Count.", "answer": {"kind": "numeric", "value": 3, "calc": "1+2"}},
        {"kind": "explain", "prompt": "Why [[m:der]]?", "key_points": ["[[1:gender]]"],
         "sample_answer": "Because [[m:der Tisch]] is masculine."}
    ]})
    .to_string()
}

#[test]
fn marks_stay_in_the_explanation_and_leave_the_task() {
    let checked = check_practice(
        &reply("Think of [[1:gender]].", "[[m:der]]"),
        false,
        &request(),
    )
    .unwrap_or_else(|p| panic!("{p:?}"));
    let pack: Value = serde_json::from_str(&checked.pack.unwrap().canonical_json()).unwrap();
    let text = pack.to_string();
    let repair = "[[1:one]] [[2:two]] three and [[m:der Tisch]]";
    assert!(text.contains(repair), "{text}");
    let rest = text.replace(repair, "");
    assert!(!rest.contains("[[") && !rest.contains("\\\\hl"), "{rest}");
    assert!(rest.contains("Choose the article of Tisch."), "{rest}");
    assert!(rest.contains("$1+2$"), "{rest}");
    let steps = format!("{:?}", checked.steps);
    assert!(
        steps.contains("Because [[m:der Tisch]] is masculine."),
        "{steps}"
    );
    assert!(
        steps.contains("Why der?") && steps.contains("\"gender\""),
        "{steps}"
    );
}

#[test]
fn a_mark_hides_nothing_from_the_answer_checks() {
    let codes = |hint: &str, right: &str| -> Vec<&'static str> {
        match check_practice(&reply(hint, right), false, &request()) {
            Ok(_) => Vec::new(),
            Err(p) => p.into_iter().map(|p| p.code).collect(),
        }
    };
    // The hint names the right option once the marks are gone.
    assert_eq!(codes("It is [[m:der]].", "der"), ["hint_reveals_answer"]);
    assert_eq!(
        codes("It is d[[1:]]er.", "[[m:der]]"),
        ["hint_reveals_answer"]
    );
    // Two options that differ by their marks only read the same.
    assert_eq!(codes("Think.", "[[n:die]]"), ["same_option_text"]);
}

#[test]
fn a_drafted_pack_is_cleaned_the_same_way() {
    let mut draft: Value = serde_json::from_str(&example()).unwrap();
    let plain = check_reply(&draft.to_string(), false, &ohm_request())
        .unwrap()
        .canonical_json();
    for pointer in [
        "/title",
        "/tasks/1/prompt",
        "/tasks/2/answer/options/0/text",
    ] {
        let text = draft.pointer(pointer).unwrap().as_str().unwrap();
        *draft.pointer_mut(pointer).unwrap() = json!(format!("[[1:{text}]]"));
    }
    let marked = check_reply(&draft.to_string(), false, &ohm_request())
        .unwrap_or_else(|p| panic!("{p:?}"))
        .canonical_json();
    assert_eq!(marked, plain);
}
