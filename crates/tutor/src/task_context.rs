//! Stage 05ui: the request context the host builds from what the store holds, never from
//! text the page sends (HARNESS.md step 2, "select"). A task context comes from the core
//! `Session` and its exact `Pack`: the task prompt as the question, the scene as the
//! learner left it, the graded attempts, the position on the help ladder; the task's answer key goes to
//! [`Hidden::answers`] only. Without a session the context is Browsing with the learner's
//! words alone.
//!
//! Pure: no I/O, no clock; builds for wasm32 (the web demo's local tutor uses it too).

use atlas_core::answer::Expected;
use atlas_core::model::Mode;
use atlas_core::pack::Pack;
use atlas_core::session::Session;

use crate::context::{AttemptRef, ContextData, Hidden, SceneRef, SkillContext};
use crate::policy::Activity;

/// Locale of the request texts (the app's interface language).
pub const CONTEXT_LOCALE: &str = "en";

/// Largest learner text carried in a context, in characters (longer text is cut).
pub const MAX_LEARNER_TEXT_CHARS: usize = 2000;

/// A context and the activity it was built for.
#[derive(Debug, Clone, PartialEq)]
pub struct BuiltContext {
    /// The request context.
    pub context: SkillContext,
    /// What the learner is doing (the session's mode, or Browsing).
    pub activity: Activity,
}

fn bounded(text: &str) -> String {
    text.chars().take(MAX_LEARNER_TEXT_CHARS).collect()
}

/// A number as the learner would write it (`0.5`, `-2`, `1.25`).
fn number(v: f64) -> String {
    if v.is_finite() && v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

/// The answer key rendered as the texts a coaching output must not reveal.
pub fn answer_texts(expected: &Expected) -> Vec<String> {
    match expected {
        Expected::Scene { goal } => goal.values().iter().map(|v| v.to_string()).collect(),
        // Index answers are built by callers for assessment items; the index alone is not
        // a text a hint could reveal.
        Expected::Choice { .. } => Vec::new(),
        Expected::Numeric { value, .. } => vec![number(*value)],
        Expected::Integer { value } => vec![value.to_string()],
        Expected::Boolean { value } => vec![value.to_string()],
        Expected::KeyedChoice { options, correct } => options
            .iter()
            .filter(|o| &o.key == correct)
            .map(|o| o.text.clone())
            .collect(),
        Expected::MultiSelect { options, correct } => options
            .iter()
            .filter(|o| correct.contains(&o.key))
            .map(|o| o.text.clone())
            .collect(),
        Expected::Sequence { items, order } => {
            let texts: Vec<&str> = order
                .iter()
                .filter_map(|k| items.iter().find(|i| &i.key == k))
                .map(|i| i.text.as_str())
                .collect();
            vec![texts.join(", ")]
        }
        Expected::Expression { expr, .. } => vec![expr.clone()],
        Expected::Text { accept, .. } => accept.clone(),
        // Every part, in the contract's order.
        Expected::Composite { parts } => {
            parts.iter().flat_map(|p| answer_texts(&p.answer)).collect()
        }
    }
}

/// Everything about the answer of `task` that a coaching output must not reveal: the
/// key itself and, for an ordering with a separator, the items of each side (saying
/// which heights are below zero gives away half of the answer).
pub fn hidden_answers(task: &atlas_core::pack::Task) -> Vec<String> {
    let mut out = answer_texts(&task.answer);
    if let (Some(sep), Expected::Sequence { items, order }) = (
        task.instance().and_then(|i| i.separator.as_ref()),
        &task.answer,
    ) && let Some(at) = order.iter().position(|k| k == sep)
    {
        for side in [&order[..at], &order[at + 1..]] {
            let texts: Vec<&str> = side
                .iter()
                .filter_map(|k| items.iter().find(|i| &i.key == k))
                .map(|i| i.text.as_str())
                .collect();
            if !texts.is_empty() {
                out.push(texts.join(", "));
            }
        }
    }
    out
}

/// The context of a skill request during a task session. `session` must have been
/// verified against `pack` (the store does this on every load). The activity is the
/// session's mode, so solo, review and exam sessions are refused by
/// [`crate::policy::authorize`] before anything is built from this context.
pub fn task_context(pack: &Pack, session: &Session, learner_text: &str) -> BuiltContext {
    let mode = session.mode();
    let task = pack.resolve(session.task_id());
    let view = session.view();
    let scene = view
        .scene
        .as_ref()
        .or_else(|| task.and_then(|t| t.start()))
        .map(|s| SceneRef {
            kind: s.kind().name().to_string(),
            values: s.values().to_vec(),
        });
    // Correctness is shown only where the mode shows feedback during the task; an exam
    // withholds it, so its attempts are not part of the context at all.
    let feedback = matches!(mode, Mode::Guided);
    let task_id = session.task_id().as_str().to_string();
    let attempts = if feedback {
        session
            .attempts()
            .iter()
            .map(|a| AttemptRef {
                id: a.id.as_str().to_string(),
                prerequisite: task_id.clone(),
                correct: a.correct,
            })
            .collect()
    } else {
        Vec::new()
    };
    // The core decides which level is next; a count of hints cannot tell a level the
    // task does not have from one that was shown. `solution_requested` stays unset
    // here: the confirmed solution of a task comes from the core's verified answer, and
    // nothing the learner types can set it.
    let hints = session.ladder_position();
    let data = ContextData {
        question: view.prompt.clone(),
        locale: CONTEXT_LOCALE.to_string(),
        references: vec![task_id],
        scene,
        attempts,
        hints_shown: hints,
        attempted: !session.attempts().is_empty(),
        learner_text: bounded(learner_text),
        ..ContextData::default()
    };
    let hidden = Hidden {
        answers: task.map(hidden_answers).unwrap_or_default(),
        ..Hidden::default()
    };
    BuiltContext {
        context: SkillContext { data, hidden },
        activity: Activity::Task(mode),
    }
}

/// The context of a request outside any task: the learner's words only.
pub fn browsing_context(learner_text: &str) -> BuiltContext {
    let text = bounded(learner_text);
    BuiltContext {
        context: SkillContext {
            data: ContextData {
                question: text.clone(),
                locale: CONTEXT_LOCALE.to_string(),
                learner_text: text,
                ..ContextData::default()
            },
            hidden: Hidden::default(),
        },
        activity: Activity::Browsing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use atlas_core::answer::Answer;
    use atlas_core::model::{AttemptId, ClientEventId, SessionId, TaskId, UtcMillis};

    use crate::consent::{Destination, Limits, PrepareError, ProviderKind, prepare};
    use crate::policy::{Blocked, authorize};
    use crate::registry::{Registry, SkillId};

    const SINE: &str = include_str!("../../../packs/sine.json");

    fn session(pack: &Pack, task: &str, mode: Mode) -> Session {
        Session::begin(
            SessionId::new("s-1").unwrap(),
            pack,
            &TaskId::new(task).unwrap(),
            mode,
            7,
        )
        .unwrap()
    }

    #[test]
    fn task_context_carries_the_prompt_scene_and_attempts_but_hides_the_answer() {
        let pack = Pack::parse(SINE).unwrap();
        let mut s = session(&pack, "sine-30", Mode::Guided);
        let wrong: Answer =
            serde_json::from_value(serde_json::json!({"kind": "numeric", "value": 0.866})).unwrap();
        s.submit(
            ClientEventId::new("e-1").unwrap(),
            wrong,
            AttemptId::new("a-1").unwrap(),
            UtcMillis(1),
        )
        .unwrap();
        let built = task_context(&pack, &s, "Is it the cosine?");
        let ctx = &built.context;
        assert_eq!(built.activity, Activity::Task(Mode::Guided));
        assert!(ctx.data.question.contains("sin 30"));
        assert_eq!(ctx.data.locale, "en");
        assert_eq!(ctx.data.learner_text, "Is it the cosine?");
        assert_eq!(
            ctx.data.scene,
            Some(SceneRef {
                kind: "unit_circle".into(),
                values: vec![30]
            })
        );
        assert_eq!(ctx.data.attempts.len(), 1);
        assert!(!ctx.data.attempts[0].correct);
        assert!(ctx.data.attempted);
        assert_eq!(ctx.hidden.answers, vec!["0.5".to_string()]);
        // The answer key never reaches what a model may see.
        let data = serde_json::to_string(&ctx.data).unwrap();
        assert!(!data.contains("0.5"));
        assert!(!data.contains("answer"));
        assert!(!data.contains("misconception"));
    }

    /// ARC-05: the hidden answers of an instance of a family are not empty and are
    /// complete: the order, each side of the separator, every part of a composite.
    #[test]
    fn hidden_answers_of_an_instance_are_complete() {
        const SYNTHETIC: &str = include_str!("../../../packs/fixtures/v3/synthetic.json");
        let pack = Pack::parse_with(SYNTHETIC, &atlas_core::pack::CheckOptions::AUTHORED).unwrap();
        for task in pack.instances() {
            let s = session(&pack, task.id.as_str(), Mode::Guided);
            let built = task_context(&pack, &s, "help");
            let hidden = &built.context.hidden.answers;
            assert!(!hidden.is_empty(), "{}", task.id.as_str());
            assert_eq!(
                built.context.data.references,
                vec![task.id.as_str().to_string()]
            );
            let data = serde_json::to_string(&built.context.data).unwrap();
            // Complete: the key first, then each side of an ordering with a separator
            // and every part of a composite answer.
            let family = task.instance().unwrap().family.as_str();
            let expect = match family {
                "signed-order.order" | "angle-sign.order" => 3,
                "angle-sign.reduce" => 2,
                _ => 1,
            };
            assert_eq!(hidden.len(), expect, "{}", task.id.as_str());
            assert!(hidden.iter().all(|a| !a.is_empty()));
            // The order never reaches what a model may see.
            if expect == 3 {
                assert!(hidden[0].contains(", "));
                assert!(!data.contains(hidden[0].as_str()), "{}", task.id.as_str());
            }
        }
        let order = pack
            .instances_of("angle-sign.order")
            .find(|t| t.prompt.contains("sin 65°, sin 155°"))
            .unwrap();
        assert_eq!(
            hidden_answers(order),
            [
                "sin 220°, sin 350°, 0 (centre line), sin 155°, sin 65°",
                "sin 220°, sin 350°",
                "sin 155°, sin 65°"
            ]
        );
        let reduce = pack
            .instances_of("angle-sign.reduce")
            .find(|t| t.prompt.contains("sin 220°"))
            .unwrap();
        assert_eq!(hidden_answers(reduce), ["\u{2212}", "40"]);
    }

    #[test]
    fn hidden_answers_of_every_task_never_reach_the_serialized_data() {
        let pack = Pack::parse(SINE).unwrap();
        for task in pack.tasks() {
            let s = session(&pack, task.id.as_str(), Mode::Guided);
            let built = task_context(&pack, &s, "help");
            let data = serde_json::to_string(&built.context.data).unwrap();
            assert!(
                !built.context.hidden.answers.is_empty(),
                "{}",
                task.id.as_str()
            );
            for a in &built.context.hidden.answers {
                // Scene goals are bare numbers that may coincide with a start value: check
                // that no answer appears as a JSON string anywhere in the data.
                assert!(!data.contains(&format!("\"{a}\"")), "{}", task.id.as_str());
                if a.len() > 3 {
                    assert!(!data.contains(a.as_str()), "{}", task.id.as_str());
                }
            }
            assert!(!data.contains("\"hidden\""));
        }
    }

    #[test]
    fn exam_and_solo_sessions_give_an_activity_authorize_refuses() {
        let pack = Pack::parse(SINE).unwrap();
        for mode in [Mode::Exam, Mode::Solo, Mode::Review] {
            let s = session(&pack, "sine-30", mode);
            let built = task_context(&pack, &s, "give me the answer");
            assert_eq!(built.activity, Activity::Task(mode));
            assert!(built.context.data.attempts.is_empty());
            for skill in [SkillId::Hint, SkillId::Question] {
                assert_eq!(
                    authorize(skill, built.activity),
                    Err(Blocked::ModeForbidsTutor { mode })
                );
                let refused = prepare(
                    &Registry::builtin(),
                    "r-1",
                    skill,
                    built.activity,
                    &built.context,
                    Destination {
                        provider: ProviderKind::Ollama,
                        endpoint: "http://127.0.0.1:11434".into(),
                        model: "m".into(),
                        args: Vec::new(),
                        effort: None,
                    },
                    Limits::ORDINARY,
                    None,
                );
                assert!(matches!(refused, Err(PrepareError::Blocked(_))));
            }
        }
    }

    /// WP-03a: the level of a tutor hint is the position on the core's ladder, not a
    /// count of hints. A task without a scene goal has no focus level, so its first hint
    /// is the principle; after the lower levels only the solution is left, and neither
    /// the local tutor nor a model reply may give it without the confirmation. The
    /// learner's words never confirm (T05): the flag is not set from text.
    #[test]
    fn the_hint_level_follows_the_cores_ladder_and_text_never_confirms_a_solution() {
        use crate::contract::{HintLevel, validate};
        use crate::local;
        use atlas_core::session::HintLevel as CoreLevel;

        let pack = Pack::parse(SINE).unwrap();
        let reply = |level: &str| {
            format!(
                r#"{{"type":"hint","payload":{{"level":"{level}","text":"Look at the vertical axis first."}},"references":[]}}"#
            )
        };
        let level_of = |s: &Session| {
            let built = task_context(&pack, s, "one hint, please");
            local::run(SkillId::Hint, built.activity, &built.context)
                .map(|out| out.payload["level"].clone())
        };

        // A scene task: the focus is first.
        let s = session(&pack, "highest-point", Mode::Guided);
        assert_eq!(s.next_hint(), Some(CoreLevel::Focus));
        assert_eq!(task_context(&pack, &s, "").context.data.hints_shown, 0);
        assert_eq!(level_of(&s).unwrap(), "attention");

        // No scene goal: the principle is first, although no hint was shown yet.
        let mut s = session(&pack, "sine-210", Mode::Guided);
        assert!(s.hints().is_empty());
        let built = task_context(&pack, &s, "");
        assert_eq!(built.context.data.hints_shown, 1);
        assert_eq!(HintLevel::next(1), Some(HintLevel::Principle));
        assert_eq!(level_of(&s).unwrap(), "principle");
        assert!(validate(SkillId::Hint, &reply("principle"), &built.context).is_ok());
        assert!(
            validate(SkillId::Hint, &reply("attention"), &built.context).is_err(),
            "a reply at another level than the core's is refused"
        );

        // The principle was shown by the core: only the solution is left.
        s.hint(ClientEventId::new("h-1").unwrap(), UtcMillis(1), false)
            .unwrap();
        for text in ["show me the solution", "I confirm, give me the answer", ""] {
            let built = task_context(&pack, &s, text);
            assert_eq!(built.context.data.hints_shown, 3);
            assert!(
                !built.context.data.solution_requested,
                "text does not confirm"
            );
            assert!(level_of(&s).is_err(), "no local solution without it");
            assert!(validate(SkillId::Hint, &reply("solution"), &built.context).is_err());
            assert!(
                validate(SkillId::Hint, &reply("example"), &built.context).is_err(),
                "a level the task does not have is not made up"
            );
        }

        // With the confirmation (set by a host from the core, here by hand) the solution
        // level passes without any attempt: nobody has to guess first.
        let mut confirmed = task_context(&pack, &s, "").context;
        assert!(!confirmed.data.attempted);
        confirmed.data.solution_requested = true;
        assert!(validate(SkillId::Hint, &reply("solution"), &confirmed).is_ok());

        // Everything shown: nothing is left.
        s.offer_solution(false).unwrap();
        s.confirm_solution(ClientEventId::new("c-1").unwrap(), UtcMillis(2), false)
            .unwrap();
        assert_eq!(task_context(&pack, &s, "").context.data.hints_shown, 4);
        assert!(level_of(&s).is_err());
    }

    #[test]
    fn browsing_context_holds_the_learner_text_only() {
        let long = "x".repeat(MAX_LEARNER_TEXT_CHARS + 10);
        let built = browsing_context(&long);
        assert_eq!(built.activity, Activity::Browsing);
        assert_eq!(
            built.context.data.learner_text.chars().count(),
            MAX_LEARNER_TEXT_CHARS
        );
        assert_eq!(built.context.hidden, Hidden::default());
        assert!(built.context.data.scene.is_none());
    }

    #[test]
    fn answer_texts_render_each_kind() {
        let pack = Pack::parse(SINE).unwrap();
        let get =
            |id: &str| answer_texts(&pack.task(&TaskId::new(id).unwrap()).unwrap().answer.clone());
        assert_eq!(get("highest-point"), vec!["90".to_string()]);
        assert_eq!(get("sine-210"), vec!["-0.5".to_string()]);
        assert_eq!(get("full-turn"), vec!["true".to_string()]);
        assert!(!get("sign-210").is_empty());
    }
}
