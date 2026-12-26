//! Typed text answers: wire limits, grading, near misses, the rules of a contract and what
//! a near miss leaves behind (nothing).

use atlas_core::answer::{Answer, AnswerError, Expected, InputSpec, NearMiss};
use atlas_core::assessment::{AssessmentError, AssessmentKind, AssessmentRun, items_from_pack};
use atlas_core::model::{
    AttemptId, ClientEventId, Mode, RequestId, RunId, SessionId, TaskId, UtcMillis,
};
use atlas_core::pack::{CheckOptions, Pack, all_codes};
use atlas_core::port::ErrorEnvelope;
use atlas_core::session::{Session, SessionError};
use serde_json::{Value, json};

fn text(s: &str) -> Answer {
    Answer::Text { text: s.into() }
}

fn contract(v: Value) -> Expected {
    serde_json::from_value(v).expect("contract")
}

fn dem() -> Expected {
    contract(
        json!({"kind": "text", "accept": ["dem"], "alt": ["den", "der"],
                    "say": "the article, dative", "lang": "de"}),
    )
}

fn graded(e: &Expected, given: &str) -> Result<bool, NearMiss> {
    match e.check(&text(given)) {
        Ok(v) => Ok(v.correct),
        Err(AnswerError::NotAsked { why }) => Err(why),
        Err(other) => panic!("{other}"),
    }
}

#[test]
fn the_wire_form_takes_one_short_line() {
    let read = |v: Value| serde_json::from_value::<Answer>(v);
    let a = read(json!({"kind": "text", "text": "dem"})).unwrap();
    assert_eq!(a, text("dem"));
    assert_eq!(
        serde_json::to_string(&a).unwrap(),
        r#"{"kind":"text","text":"dem"}"#
    );
    for (s, ok) in [
        ("", false),
        ("   ", false),
        ("a", true),
        (&"ö".repeat(200), true),
        (&"ö".repeat(201), false),
        ("a\nb", false),
        ("a\tb", false),
        ("a\u{0}b", false),
    ] {
        assert_eq!(
            read(json!({"kind": "text", "text": s})).is_ok(),
            ok,
            "{s:?}"
        );
        assert_eq!(text(s).validate().is_ok(), ok, "{s:?}");
    }
    assert!(read(json!({"kind": "text", "value": "a"})).is_err());
    assert!(read(json!({"kind": "text", "text": "a", "key": "a"})).is_err());
    assert!(!text("a").is_guessable());
}

#[test]
fn an_accepted_answer_wins_an_alt_is_neither_and_the_rest_is_wrong() {
    let e = dem();
    for right in ["dem", " Dem ", "DEM.", "dem !", "dem?"] {
        assert_eq!(graded(&e, right), Ok(true), "{right}");
    }
    assert_eq!(graded(&e, "den"), Err(NearMiss::Other));
    assert_eq!(graded(&e, "Der."), Err(NearMiss::Other));
    for wrong in ["das", "de", "demm", "?"] {
        assert_eq!(graded(&e, wrong), Ok(false), "{wrong}");
    }
    // An alt that equals an accepted answer is refused, so acceptance cannot be hidden.
    let both = Expected::Text {
        accept: vec!["dem".into()],
        alt: vec!["Dem".into()],
        say: "x".into(),
        lang: None,
        case_sensitive: false,
    };
    assert_eq!(both.validate(), Err(AnswerError::MalformedKey));
    assert!(!e.is_guessable());
    assert_eq!(e.solution(), text("dem"));
}

#[test]
fn case_and_german_spelling_are_near_misses() {
    let tisch = contract(
        json!({"kind": "text", "accept": ["Tisch"], "say": "the noun",
                                "lang": "de", "case_sensitive": true}),
    );
    assert_eq!(graded(&tisch, "Tisch"), Ok(true));
    assert_eq!(graded(&tisch, "tisch"), Err(NearMiss::Case));
    assert_eq!(graded(&tisch, "TISCH"), Err(NearMiss::Case));
    assert_eq!(graded(&tisch, "Tsch"), Ok(false));

    let word = |w: &str, lang: Value| {
        contract(json!({"kind": "text", "accept": [w], "say": "one word", "lang": lang}))
    };
    let schoen = word("schön", json!("de"));
    assert_eq!(graded(&schoen, "schoen"), Err(NearMiss::Spelling));
    assert_eq!(graded(&schoen, "Schoen."), Err(NearMiss::Spelling));
    assert_eq!(graded(&schoen, "schon"), Ok(false));
    // A combining umlaut is the same letter.
    assert_eq!(graded(&schoen, "scho\u{308}n"), Ok(true));
    assert_eq!(
        graded(&word("sch\u{6f}\u{308}n", json!("de")), "schön"),
        Ok(true)
    );
    // Only German spells umlauts out.
    for lang in [Value::Null, json!("sv")] {
        assert_eq!(graded(&word("schön", lang), "schoen"), Ok(false));
    }
    let strasse = word("Straße", json!("de-AT"));
    assert_eq!(graded(&strasse, "Strasse"), Err(NearMiss::Spelling));
    assert_eq!(
        graded(&word("Über", json!("de")), "ueber"),
        Err(NearMiss::Spelling)
    );
    // Not the other way round: these are other words.
    assert_eq!(graded(&word("Masse", json!("de")), "Maße"), Ok(false));
    assert_eq!(graded(&word("Feuer", json!("de")), "Feür"), Ok(false));
}

#[test]
fn normalization_folds_marks_but_not_letters() {
    let one = |w: &str| contract(json!({"kind": "text", "accept": [w], "say": "one word"}));
    assert_eq!(graded(&one("ёлка"), "елка"), Ok(true));
    assert_eq!(graded(&one("елка"), "Е\u{308}лка"), Ok(true));
    assert_eq!(graded(&one("мой"), "мои"), Ok(false));
    assert_eq!(graded(&one("мой"), "мои\u{306}"), Ok(true));
    assert_eq!(graded(&one("l'eau"), "l’eau"), Ok(true));
    assert_eq!(graded(&one("well-known"), "well – known"), Ok(false));
    assert_eq!(graded(&one("well-known"), "well\u{2013}known"), Ok(true));
    assert_eq!(graded(&one("ich bin"), "  ich \u{a0} bin…"), Ok(false));
    assert_eq!(graded(&one("ich bin"), "  ich \u{a0} bin."), Ok(true));
}

fn pack_with(answer: Value) -> String {
    json!({
        "schema": 2, "id": "gen.t", "rev": 1, "locale": "de", "title": "Dativ",
        "goals": ["t"],
        "tasks": [{"id": "t", "title": "Artikel", "prompt": "Ich helfe ___ Mann.",
                   "hint": "helfen takes the dative.", "answer": answer}]
    })
    .to_string()
}

fn pack() -> Pack {
    let answer = json!({"kind": "text", "accept": ["dem"], "alt": ["den", "der"],
                        "say": "the article", "lang": "de", "case_sensitive": true});
    Pack::parse_with(&pack_with(answer), &CheckOptions::PRACTICE).expect("pack")
}

fn faults(answer: Value) -> Vec<(&'static str, String)> {
    Pack::check_practice(&pack_with(answer))
        .problems
        .into_iter()
        .inspect(|p| assert!(all_codes().contains(&p.code), "{}", p.code))
        .map(|p| (p.code, p.path))
        .collect()
}

#[test]
fn a_contract_is_checked_text_by_text() {
    let at = |code: &'static str, tail: &str| vec![(code, format!("/tasks/0/answer{tail}"))];
    let with = |accept: Value, alt: Value, say: &str| {
        faults(json!({"kind": "text", "accept": accept, "alt": alt, "say": say}))
    };
    let many = |n: usize| (0..n).map(|i| format!("w{i}")).collect::<Vec<_>>();
    assert_eq!(with(json!(["dem"]), json!([]), "the article"), []);
    assert_eq!(with(json!(many(8)), json!(many(0)), "a word"), []);
    assert_eq!(
        with(json!([]), json!([]), "a word"),
        at("too_few_items", "/accept")
    );
    assert_eq!(
        with(json!(many(9)), json!([]), "a word"),
        at("too_many_items", "/accept")
    );
    assert_eq!(
        with(json!(["a"]), json!(many(9)), "s"),
        at("too_many_items", "/alt")
    );
    assert_eq!(
        with(json!([" "]), json!([]), "a word"),
        at("empty_text", "/accept/0")
    );
    assert_eq!(
        with(json!(["a", "..."]), json!([]), "s"),
        at("empty_text", "/accept/1")
    );
    assert_eq!(
        with(json!(["a\nb"]), json!([]), "s"),
        at("control_character", "/accept/0")
    );
    assert_eq!(with(json!(["x".repeat(200)]), json!([]), "s"), []);
    assert_eq!(
        with(json!(["x".repeat(201)]), json!([]), "s"),
        at("text_too_long", "/accept/0")
    );
    // Every repeat is named, not only the first, and case alone is a repeat.
    assert_eq!(
        with(json!(["dem", "Dem", "dem."]), json!([]), "s"),
        [
            ("duplicate_entry", "/tasks/0/answer/accept/1".to_string()),
            ("duplicate_entry", "/tasks/0/answer/accept/2".to_string()),
        ]
    );
    assert_eq!(
        faults(json!({"kind": "text", "accept": ["Sie", "sie"], "say": "s",
                      "case_sensitive": true})),
        []
    );
    assert_eq!(
        with(json!(["dem"]), json!(["den", "DEM"]), "s"),
        at("duplicate_entry", "/alt/1")
    );
    assert_eq!(
        with(json!(["a"]), json!([]), "  "),
        at("empty_text", "/say")
    );
    assert_eq!(with(json!(["a"]), json!([]), &"s".repeat(160)), []);
    assert_eq!(
        with(json!(["a"]), json!([]), &"s".repeat(161)),
        at("text_too_long", "/say")
    );
    assert_eq!(
        with(json!(["dem"]), json!([]), "write DEM, the article"),
        at("scene_reveals_answer", "/say")
    );
    assert_eq!(with(json!(["der"]), json!([]), "der oder die?").len(), 1);
    assert_eq!(
        with(json!(["der"]), json!([]), "one or the other: oder"),
        []
    );
    assert_eq!(
        faults(json!({"kind": "text", "accept": ["a"], "say": "s", "lang": "German"})),
        at("invalid_locale", "/lang")
    );
    assert_eq!(
        faults(json!({"kind": "text", "accept": ["a", 1], "say": "s"})),
        at("wrong_type", "/accept/1")
    );
    assert_eq!(
        faults(json!({"kind": "text", "accept": ["a"]})),
        at("missing_field", "/say")
    );
}

#[test]
fn a_text_pack_round_trips_and_its_view_holds_no_answer() {
    let p = pack();
    let again = Pack::parse_with(&p.canonical_json(), &CheckOptions::PRACTICE).unwrap();
    assert_eq!(again.canonical_json(), p.canonical_json());
    let task = p.task(&TaskId::new("t").unwrap()).unwrap();
    assert_eq!(
        task.answer.input(1),
        InputSpec::Text {
            say: "the article".into(),
            lang: Some("de".into())
        }
    );
    assert_eq!(
        serde_json::to_string(&task.answer.input(1)).unwrap(),
        r#"{"kind":"text","say":"the article","lang":"de"}"#
    );
}

#[test]
fn a_near_miss_leaves_no_attempt_and_costs_nothing() {
    let p = pack();
    let task = TaskId::new("t").unwrap();
    let id = SessionId::new("s").unwrap();
    let mut s = Session::begin(id, &p, &task, Mode::Guided, 1).unwrap();
    let event = |n: u32| ClientEventId::new(format!("e-{n}")).unwrap();
    let attempt = AttemptId::new("a-1").unwrap();
    for (given, why) in [("den", "other"), ("Dem", "case"), ("den", "other")] {
        let err = s
            .submit(event(1), text(given), attempt.clone(), UtcMillis(1))
            .unwrap_err();
        let envelope = ErrorEnvelope::from_session(RequestId::new("r").unwrap(), &err);
        let wire = serde_json::to_value(&envelope).unwrap();
        assert_eq!(wire["detail"], json!({"kind": "not_asked", "why": why}));
        assert!(matches!(err, SessionError::InvalidAnswer { .. }));
        assert!(!wire.to_string().contains(given), "no learner text");
        assert!(s.attempts().is_empty());
    }
    // The same event then carries the real answer: nothing was taken by the near misses.
    let done = s
        .submit(event(1), text("dem"), attempt, UtcMillis(2))
        .unwrap();
    assert_eq!((done.receipt.correct, done.replayed), (Some(true), false));
    assert_eq!((s.attempts().len(), s.attempts()[0].hints), (1, 0));
    let snapshot = serde_json::to_string(&s).unwrap();
    assert_eq!(serde_json::from_str::<Session>(&snapshot).unwrap(), s);
}

#[test]
fn an_assessment_refuses_a_near_miss_and_keeps_the_item() {
    let p = pack();
    let mut run = AssessmentRun::start(
        RunId::new("r").unwrap(),
        AssessmentKind::DelayedTransfer,
        items_from_pack(&p),
        1,
        UtcMillis(0),
    )
    .unwrap();
    let err = run.submit(text("der")).unwrap_err();
    assert!(matches!(
        err,
        AssessmentError::InvalidAnswer {
            error: AnswerError::NotAsked {
                why: NearMiss::Other
            }
        }
    ));
    let envelope = ErrorEnvelope::from_assessment(RequestId::new("r").unwrap(), &err);
    assert_eq!(
        serde_json::to_value(envelope).unwrap()["detail"],
        json!({"kind": "not_asked", "why": "other"})
    );
    assert_eq!(run.cursor(), 0);
    assert_eq!(run.submit(text("dem")).unwrap(), 1);
}
