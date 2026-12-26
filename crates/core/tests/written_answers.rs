//! The written form of an answer: grouped digits, decimal commas, school signs, stray
//! punctuation and words repeated from beside a gap. Every case goes through the path a host
//! takes (`Session::submit`, an assessment, a review), and a form that is not graded leaves
//! nothing behind. Records made before these rules keep their verdicts.

use atlas_core::answer::{Answer, AnswerError, NearMiss};
use atlas_core::assessment::{AssessmentError, AssessmentKind, AssessmentRun, items_from_pack};
use atlas_core::model::{AttemptId, ClientEventId, Mode, RunId, SessionId, TaskId, UtcMillis};
use atlas_core::pack::{CheckOptions, Pack};
use atlas_core::schedule::{Fsrs, ReviewKind, review_answer};
use atlas_core::session::{Session, SessionError};
use proptest::prelude::*;
use serde_json::{Value, json};

fn pack_of(prompt: &str, answer: Value) -> Pack {
    let text = json!({
        "schema": 2, "id": "gen.w", "rev": 1, "locale": "de", "title": "Forms",
        "goals": ["t"],
        "tasks": [{"id": "t", "title": "Task", "prompt": prompt, "hint": "Think again.",
                   "answer": answer}]
    })
    .to_string();
    Pack::parse_with(&text, &CheckOptions::PRACTICE).expect("pack")
}

fn task() -> TaskId {
    TaskId::new("t").unwrap()
}

fn session(pack: &Pack) -> Session {
    let id = SessionId::new("s").unwrap();
    Session::begin(id, pack, &task(), Mode::Guided, 1).unwrap()
}

/// What one submission of a fresh session gives: right, wrong, or the reason it was not
/// taken as an attempt.
#[derive(Debug, Clone, PartialEq)]
enum Got {
    Right,
    Wrong,
    Again(NearMiss),
    Unreadable,
}

fn submit(pack: &Pack, answer: Answer) -> (Got, Session) {
    let mut s = session(pack);
    let got = match s.submit(
        ClientEventId::new("e-1").unwrap(),
        answer,
        AttemptId::new("a-1").unwrap(),
        UtcMillis(1),
    ) {
        Ok(done) if done.receipt.correct == Some(true) => Got::Right,
        Ok(_) => Got::Wrong,
        Err(SessionError::InvalidAnswer {
            error: AnswerError::NotAsked { why },
        }) => Got::Again(why),
        Err(SessionError::InvalidAnswer {
            error: AnswerError::Expression { .. },
        }) => Got::Unreadable,
        Err(other) => panic!("{other}"),
    };
    if matches!(got, Got::Again(_) | Got::Unreadable) {
        assert!(s.attempts().is_empty(), "nothing is recorded");
    }
    (got, s)
}

fn typed(kind: &str, text: &str) -> Answer {
    serde_json::from_value(json!({"kind": kind, "text": text})).expect("a typed answer")
}

fn text(s: &str) -> Answer {
    Answer::Text { text: s.into() }
}

fn expression(s: &str) -> Answer {
    Answer::Expression { text: s.into() }
}

fn integer(value: i64) -> Pack {
    pack_of("How many?", json!({"kind": "integer", "value": value}))
}

fn numeric(value: f64) -> Pack {
    pack_of("How much?", json!({"kind": "numeric", "value": value}))
}

#[test]
fn grouped_digits_and_decimal_commas_are_numbers() {
    let whole = integer(100_000);
    for given in [
        "100000",
        " 100000 ",
        "100 000",
        "100\u{a0}000",
        "100\u{202f}000",
        "100\u{2009}000",
        "100'000",
        "100\u{2019}000",
        "+100 000",
    ] {
        assert_eq!(
            submit(&whole, typed("integer", given)).0,
            Got::Right,
            "{given:?}"
        );
    }
    for (value, given) in [
        (5050, "5 050"),
        (1_000_000, "1.000.000"),
        (1_000_000, "1,000,000"),
        (-3, "\u{2212}3"),
    ] {
        assert_eq!(
            submit(&integer(value), typed("integer", given)).0,
            Got::Right,
            "{given:?}"
        );
    }
    for (value, given) in [
        (0.5, "0,5"),
        (0.5, ".5"),
        (-3.5, "\u{2212}3,5"),
        (4.0, "4."),
        (1000.5, "1 000,5"),
        (1000.5, "1,000.5"),
        (1000.5, "1.000,5"),
        (4.321, "4,3210"),
        (0.125, "0.125"),
        (1234.567, "1234.567"),
    ] {
        assert_eq!(
            submit(&numeric(value), typed("numeric", given)).0,
            Got::Right,
            "{given:?}"
        );
    }
}

#[test]
fn a_form_with_two_readings_is_asked_back_whatever_the_key_is() {
    // Only the grouped reading is right, only the decimal one, and neither.
    for (value, given) in [
        (100_000.0, "100,000"),
        (100.0, "100,000"),
        (7.0, "100,000"),
        (1000.0, "1.000"),
        (1.0, "1.000"),
        (20_000.0, "20.000"),
        (-1000.0, "\u{2212}1,000"),
    ] {
        let got = submit(&numeric(value), typed("numeric", given)).0;
        assert_eq!(got, Got::Again(NearMiss::Separator), "{value} {given:?}");
    }
    for given in ["100,000", "100.000", "1.000"] {
        let got = submit(&integer(100_000), typed("integer", given)).0;
        assert_eq!(got, Got::Again(NearMiss::Separator), "{given:?}");
    }
}

#[test]
fn what_is_no_number_is_asked_back() {
    for given in [
        "",
        "abc",
        "1e3",
        "10 00",
        "1 0000",
        "1234 567",
        "0 000",
        "1,2,3",
        "1 000'000",
        "--1",
        "4 A",
    ] {
        let got = submit(&numeric(1.0), typed("numeric", given)).0;
        assert_eq!(got, Got::Again(NearMiss::Number), "{given:?}");
    }
    for given in ["", "5,5", "4.", "abc", "9007199254740993", "1,000.5"] {
        let got = submit(&integer(5), typed("integer", given)).0;
        assert_eq!(got, Got::Again(NearMiss::Whole), "{given:?}");
    }
    let limit = 1_i64 << 53;
    assert_eq!(
        submit(&integer(limit), typed("integer", "9 007 199 254 740 992")).0,
        Got::Right
    );
    // The wire takes at most 200 characters.
    for (chars, fits) in [(200, true), (201, false)] {
        let wire = json!({"kind": "numeric", "text": "1".repeat(chars)});
        assert_eq!(
            serde_json::from_value::<Answer>(wire).is_ok(),
            fits,
            "{chars}"
        );
    }
    let both = json!({"kind": "numeric", "text": "1", "value": 1});
    assert!(serde_json::from_value::<Answer>(both).is_err());
}

fn formula(expr: &str, vars: Value) -> Pack {
    pack_of(
        "Write it.",
        json!({"kind": "expression", "expr": expr, "vars": vars}),
    )
}

#[test]
fn school_signs_are_read_in_expressions() {
    let n = json!({"n": [0, 6]});
    let halves = formula("64/2^n", n);
    for given in [
        "64 : 2^n",
        "64 \u{f7} 2^n",
        "64 : 2\u{207f}",
        "y = 64/2^n",
        "f(n) = 64 : 2^n",
        "  T=64/2^n",
    ] {
        assert_eq!(
            submit(&halves, expression(given)).0,
            Got::Right,
            "{given:?}"
        );
    }
    let cone = formula("r^2*h/3", json!({"r": [1, 5], "h": [2, 9]}));
    for given in ["r²h/3", "r\u{b2} · h \u{f7} 3", "V = r² ∙ h / 3", "r²×h:3"] {
        assert_eq!(submit(&cone, expression(given)).0, Got::Right, "{given:?}");
    }
    let wave = formula("3*sin(pi*t)", json!({"t": [0, 4]}));
    for given in ["3 sin(πt)", "3·sin(t·π)", "y = 3sin(πt)"] {
        assert_eq!(submit(&wave, expression(given)).0, Got::Right, "{given:?}");
    }
    let quarter = formula("0.25*U", json!({"U": [0, 16]}));
    for given in ["0,25*U", "0,25U", "U : 4", "I = U/4"] {
        assert_eq!(
            submit(&quarter, expression(given)).0,
            Got::Right,
            "{given:?}"
        );
    }
    let parabola = formula("(x-2)^2-1", json!({"x": [-5, 5]}));
    for given in ["(x-2)² - 1", "y = (x\u{2212}2)² \u{2212} 1"] {
        assert_eq!(
            submit(&parabola, expression(given)).0,
            Got::Right,
            "{given:?}"
        );
    }
    let shifted = formula("x+100000", json!({"x": [-5, 5]}));
    for given in ["x + 100 000", "x+100\u{a0}000", "x+100'000"] {
        assert_eq!(
            submit(&shifted, expression(given)).0,
            Got::Right,
            "{given:?}"
        );
    }
}

#[test]
fn a_wrong_expression_stays_wrong_and_two_readings_are_asked_back() {
    let halves = formula("64/2^n", json!({"n": [0, 6]}));
    for given in ["64 : 2", "y = 2^n : 64", "64 : 2ⁿ⁺¹"] {
        let got = submit(&halves, expression(given)).0;
        assert!(
            matches!(got, Got::Wrong | Got::Unreadable),
            "{given:?} {got:?}"
        );
    }
    let shifted = formula("x+1000", json!({"x": [-5, 5]}));
    for given in ["x + 1,000", "x + 1.000", "x+1,000*1"] {
        let got = submit(&shifted, expression(given)).0;
        assert_eq!(got, Got::Again(NearMiss::Separator), "{given:?}");
    }
    let square = formula("x^2", json!({"x": [-5, 5]}));
    for given in [
        "x = x^2",
        "x, y",
        "y = y = x^2",
        "e = x^2",
        "yy = x^2",
        "x^2 =",
        "y =",
    ] {
        assert_eq!(
            submit(&square, expression(given)).0,
            Got::Unreadable,
            "{given:?}"
        );
    }
}

#[test]
fn an_unreadable_expression_is_located_in_what_was_typed() {
    let pack = formula("x^2", json!({"x": [-5, 5]}));
    for (given, at) in [("y = x² + q", 9), ("π ; x", 2), ("x ÷ ÷ 2", 4)] {
        let mut s = session(&pack);
        let err = s
            .submit(
                ClientEventId::new("e-1").unwrap(),
                expression(given),
                AttemptId::new("a-1").unwrap(),
                UtcMillis(1),
            )
            .unwrap_err();
        let SessionError::InvalidAnswer {
            error: AnswerError::Expression { error },
        } = err
        else {
            panic!("{given}: {err}")
        };
        let found = serde_json::to_value(&error).unwrap()["at"].clone();
        assert_eq!(found, json!(at), "{given:?}");
    }
}

fn word(prompt: &str, accept: &[&str]) -> Pack {
    pack_of(
        prompt,
        json!({"kind": "text", "accept": accept, "say": "the gap", "lang": "de",
               "case_sensitive": true}),
    )
}

#[test]
fn punctuation_around_a_word_never_matters() {
    let waere = word("___ ich reich, ...", &["wäre"]);
    for given in [
        "wäre,",
        " wäre ;",
        ", wäre",
        "wäre:",
        "«wäre»",
        "'wäre'",
        "\u{201e}wäre\u{201c},",
        "\"wäre\".",
        "¿wäre?",
        "wäre!",
        ". wäre",
    ] {
        assert_eq!(submit(&waere, text(given)).0, Got::Right, "{given:?}");
    }
    assert_eq!(
        submit(&waere, text("waere,")).0,
        Got::Again(NearMiss::Spelling)
    );
    assert_eq!(submit(&waere, text("Wäre,")).0, Got::Again(NearMiss::Case));
    assert_eq!(submit(&waere, text("war,")).0, Got::Wrong);
}

#[test]
fn punctuation_that_carries_meaning_stays() {
    // Python and numbers: what looks like punctuation is part of the answer.
    for (accept, given) in [
        ("x", "!x"),
        ("5", ".5"),
        ("3", ":3"),
        ("students'", "students"),
        ("'s", "s"),
        (":", ";"),
        ("else:", "else"),
        ("\"a\"", "a"),
    ] {
        let pack = word("Write ___ here.", &[accept]);
        assert_eq!(
            submit(&pack, text(given)).0,
            Got::Wrong,
            "{accept} {given:?}"
        );
    }
    let colon = word("def f() ___", &[":"]);
    assert_eq!(submit(&colon, text(":")).0, Got::Right);
}

#[test]
fn without_a_language_quotes_and_marks_are_part_of_the_answer() {
    // "What does int('5') return?": the quotes are the mistake.
    let five = pack_of(
        "int('5') gives ___",
        json!({"kind": "text", "accept": ["5"], "say": "the value"}),
    );
    for given in ["'5'", "\"5\"", "5,", "5:", "5;"] {
        assert_eq!(submit(&five, text(given)).0, Got::Wrong, "{given}");
    }
    assert_eq!(submit(&five, text(" 5 ")).0, Got::Right);
}

#[test]
fn a_note_in_brackets_is_not_beside_the_gap() {
    let went = word("Er ___ (gehen, Präteritum) nach Hause.", &["ging"]);
    assert_eq!(submit(&went, text("ging gehen")).0, Got::Wrong);
    assert_eq!(submit(&went, text("Er ging")).0, Got::Right);
}

#[test]
fn an_open_assessment_does_not_confirm_a_name_by_its_capitals() {
    let pack = pack_of(
        "Python raises ___",
        json!({"kind": "text", "accept": ["StopIteration"], "say": "the exception"}),
    );
    let mut run = AssessmentRun::start(
        RunId::new("r").unwrap(),
        AssessmentKind::DelayedTransfer,
        items_from_pack(&pack),
        1,
        UtcMillis(0),
    )
    .unwrap();
    assert_eq!(run.submit(text("stopiteration")).unwrap(), 1);
    run.finish(UtcMillis(1)).unwrap();
    assert_eq!(run.result().unwrap().score, 1);
}

#[test]
fn words_repeated_from_beside_the_gap_are_not_a_mistake() {
    let shop = word("Ich gehe in ___ Supermarkt.", &["den"]);
    for given in [
        "den Supermarkt",
        "in den",
        "in den Supermarkt",
        "gehe in den",
        "Ich gehe in den Supermarkt.",
        "den supermarkt,",
    ] {
        assert_eq!(submit(&shop, text(given)).0, Got::Right, "{given:?}");
    }
    for given in [
        "dem Supermarkt",
        "Supermarkt den",
        "den in",
        "Den Supermarkt",
        "den Laden",
        "Supermarkt",
        "gehe den",
        "den Supermarkt Supermarkt",
    ] {
        let got = submit(&shop, text(given)).0;
        assert!(
            matches!(got, Got::Wrong | Got::Again(NearMiss::Case)),
            "{given:?} {got:?}"
        );
    }
    let since = word("Ich lerne ___ Deutsch.", &["seit zwei Jahren"]);
    for given in [
        "seit zwei Jahren Deutsch",
        "Ich lerne seit zwei Jahren Deutsch.",
    ] {
        assert_eq!(submit(&since, text(given)).0, Got::Right, "{given:?}");
    }
    assert_eq!(
        submit(&since, text("zwei seit Jahren Deutsch")).0,
        Got::Wrong
    );
    // A gap inside a word has no neighbouring word.
    let ending = word("Ich geh___ nach Hause.", &["e"]);
    assert_eq!(submit(&ending, text("e nach Hause")).0, Got::Right);
    assert_eq!(submit(&ending, text("geh e")).0, Got::Wrong);
    // Two gaps or none: nothing is taken away.
    for prompt in [
        "___ gehe in ___ Supermarkt.",
        "The article before Supermarkt?",
    ] {
        let pack = word(prompt, &["den"]);
        assert_eq!(
            submit(&pack, text("den Supermarkt")).0,
            Got::Wrong,
            "{prompt}"
        );
    }
    // Marks of meaning (D-117) are not part of a neighbouring word.
    let marked = word("Ich gehe in ___ [[m:Supermarkt]].", &["den"]);
    assert_eq!(submit(&marked, text("den Supermarkt")).0, Got::Right);
}

#[test]
fn a_name_from_a_program_in_the_wrong_case_is_neither_right_nor_wrong() {
    let pack = pack_of(
        "Python raises ___",
        json!({"kind": "text", "accept": ["StopIteration"], "say": "the exception"}),
    );
    assert_eq!(submit(&pack, text("StopIteration.")).0, Got::Right);
    for given in ["stopiteration", "Stopiteration", "STOPITERATION"] {
        assert_eq!(
            submit(&pack, text(given)).0,
            Got::Again(NearMiss::Case),
            "{given}"
        );
    }
    assert_eq!(submit(&pack, text("StopIteratio")).0, Got::Wrong);
    // An ordinary capital does not count.
    let plain = pack_of(
        "___ is the capital of France.",
        json!({"kind": "text", "accept": ["Paris"], "say": "the city"}),
    );
    assert_eq!(submit(&plain, text("paris")).0, Got::Right);
}

#[test]
fn a_typed_number_is_recorded_as_its_value_and_a_repeat_replays() {
    let pack = integer(100_000);
    let (got, mut s) = submit(&pack, typed("integer", "100 000"));
    assert_eq!(got, Got::Right);
    assert_eq!(
        serde_json::to_value(&s.attempts()[0].answer).unwrap(),
        json!({"kind": "integer", "value": 100_000})
    );
    for again in [
        typed("integer", "100 000"),
        typed("integer", "100'000"),
        Answer::Integer { value: 100_000 },
    ] {
        let done = s
            .submit(
                ClientEventId::new("e-1").unwrap(),
                again,
                AttemptId::new("a-1").unwrap(),
                UtcMillis(2),
            )
            .unwrap();
        assert!(done.replayed);
    }
    let snapshot = serde_json::to_string(&s).unwrap();
    assert_eq!(serde_json::from_str::<Session>(&snapshot).unwrap(), s);
}

/// A snapshot whose one attempt holds `recorded`, graded wrong, as an older version of the
/// core wrote it.
fn older(pack: &Pack, wrong: Answer, recorded: Answer) -> Session {
    let (got, s) = submit(pack, wrong.clone());
    assert_eq!(got, Got::Wrong);
    let mut v = serde_json::to_value(&s).unwrap();
    let attempt = &mut v["attempts"][0];
    attempt["answer"] = serde_json::to_value(&recorded).unwrap();
    attempt["answer_digest"] = json!(recorded.digest());
    serde_json::from_value(v).expect("an older record stays readable")
}

#[test]
fn a_record_graded_before_keeps_its_verdict_and_replays_as_it_was() {
    let shop = word("Ich gehe in ___ Supermarkt.", &["den"]);
    let name = pack_of(
        "Python raises ___",
        json!({"kind": "text", "accept": ["StopIteration"], "say": "the exception"}),
    );
    let thousands = formula("x+100000", json!({"x": [-5, 5]}));
    for (pack, wrong, recorded) in [
        (&shop, text("das"), text("den Supermarkt,")),
        (&thousands, expression("x"), expression("x + 100 000")),
    ] {
        let mut s = older(pack, wrong, recorded.clone());
        let done = s
            .submit(
                ClientEventId::new("e-1").unwrap(),
                recorded,
                AttemptId::new("a-1").unwrap(),
                UtcMillis(3),
            )
            .unwrap();
        assert_eq!((done.replayed, done.receipt.correct), (true, Some(false)));
    }
    // Recorded as right before the case of a name was asked about.
    let (_, mut s) = submit(&name, text("StopIteration"));
    let mut v = serde_json::to_value(&s).unwrap();
    v["attempts"][0]["answer"]["text"] = json!("stopiteration");
    v["attempts"][0]["answer_digest"] = json!(text("stopiteration").digest());
    s = serde_json::from_value(v).expect("still right");
    let done = s
        .submit(
            ClientEventId::new("e-1").unwrap(),
            text("stopiteration"),
            AttemptId::new("a-1").unwrap(),
            UtcMillis(3),
        )
        .unwrap();
    assert_eq!((done.replayed, done.receipt.correct), (true, Some(true)));
}

#[test]
fn an_assessment_and_a_review_read_the_same_way() {
    let pack = integer(100_000);
    let mut run = AssessmentRun::start(
        RunId::new("r").unwrap(),
        AssessmentKind::DelayedTransfer,
        items_from_pack(&pack),
        1,
        UtcMillis(0),
    )
    .unwrap();
    let err = run.submit(typed("integer", "100,000")).unwrap_err();
    assert!(matches!(
        err,
        AssessmentError::InvalidAnswer {
            error: AnswerError::NotAsked {
                why: NearMiss::Separator
            }
        }
    ));
    assert_eq!(run.cursor(), 0);
    assert_eq!(run.submit(typed("integer", "100 000")).unwrap(), 1);
    run.finish(UtcMillis(1)).unwrap();
    let result = run.result().unwrap();
    assert_eq!(result.score, 1);
    assert_eq!(result.items[0].given, Answer::Integer { value: 100_000 });

    let shop = word("Ich gehe in ___ Supermarkt.", &["den"]);
    for (answer, right) in [(text("in den Supermarkt"), true), (text("dem"), false)] {
        let (receipt, _) = review_answer(
            &Fsrs::default(),
            &shop,
            &task(),
            0,
            ReviewKind::Review,
            &answer,
            None,
            UtcMillis(1_000),
        )
        .unwrap();
        assert_eq!(receipt.correct, right);
    }
}

// Found by the core-logic audit (work/core-logic/tests/aud_core_defects.rs).
#[test]
fn two_numbers_side_by_side_dashes_invisible_signs_and_two_slips() {
    let linear = formula("5x-5", json!({"x": [-5, 5]}));
    assert_eq!(submit(&linear, expression("5x\u{2013}5")).0, Got::Right);
    assert_eq!(submit(&linear, expression("5x\u{200b}-5")).0, Got::Right);
    for (key, given) in [("1000*x", "10 00x"), ("x", "2 1/2 x"), ("1.2", "1..2")] {
        let pack = formula(key, json!({"x": [1, 5]}));
        assert_eq!(
            submit(&pack, expression(given)).0,
            Got::Unreadable,
            "{given}"
        );
    }
    let nice = word("___", &["schön"]);
    for given in [
        "schön\u{200b}",
        "\u{feff}schön",
        "sch\u{ad}ön",
        "schön\u{2060}",
    ] {
        assert_eq!(submit(&nice, text(given)).0, Got::Right, "{given:?}");
    }
    for (accept, given) in [
        ("Straße", "strasse"),
        ("Straße", "STRASSE"),
        ("Äpfel", "aepfel"),
        ("Tür", "tuer"),
    ] {
        let got = submit(&word("___", &[accept]), text(given)).0;
        assert_eq!(got, Got::Again(NearMiss::Spelling), "{given}");
    }
}

/// `n` with its digits grouped by `mark`.
fn grouped(n: u64, mark: &str) -> String {
    let digits = n.to_string();
    let head = (digits.len() - 1) % 3 + 1;
    let mut out = digits[..head].to_owned();
    for chunk in digits.as_bytes()[head..].chunks(3) {
        out.push_str(mark);
        out.push_str(std::str::from_utf8(chunk).unwrap());
    }
    out
}

proptest! {
    #[test]
    fn a_grouped_number_is_its_plain_form_and_no_other_number(
        n in 0_u64..(1 << 53),
        other in 0_u64..(1 << 53),
        mark in prop::sample::select(vec![" ", "\u{a0}", "\u{202f}", "\u{2009}", "'", "\u{2019}"]),
    ) {
        let pack = integer(i64::try_from(n).unwrap());
        prop_assert_eq!(submit(&pack, typed("integer", &grouped(n, mark))).0, Got::Right);
        if other != n {
            prop_assert_eq!(submit(&pack, typed("integer", &grouped(other, mark))).0, Got::Wrong);
        }
    }

    #[test]
    fn no_typed_text_panics_in_any_field(given in "\\PC{0,200}", prompt in "[a-z_ .,\\[\\]:m]{1,80}") {
        let number = typed("numeric", &given);
        let (_, _) = submit(&numeric(2.0), number);
        let _ = submit(&integer(2), typed("integer", &given));
        let _ = submit(&formula("2x", json!({"x": [0, 1]})), expression(&given));
        if !given.trim().is_empty() && !prompt.trim().is_empty() {
            let _ = submit(&word(&prompt, &["den"]), text(&given));
        }
    }

    #[test]
    fn signs_and_digits_in_any_order_never_panic(given in "[0-9 ,.'=^()xyπ²ⁿ⁻:÷·−+-]{0,200}") {
        let pack = formula("2x", json!({"x": [0, 1]}));
        let _ = submit(&pack, expression(&given));
        let _ = submit(&numeric(2.0), typed("numeric", &given));
    }

    #[test]
    fn what_is_recorded_reads_as_itself(given in "[0-9 ,.'=xyfπ²³ⁿ:÷·×−+()^-]{1,60}") {
        let pack = formula("2x", json!({"x": [0, 1]}));
        let (got, s) = submit(&pack, expression(&given));
        if matches!(got, Got::Right | Got::Wrong) {
            let recorded = s.attempts()[0].answer.clone();
            prop_assert_eq!(submit(&pack, recorded.clone()).0, got);
            let (_, again) = submit(&pack, recorded.clone());
            prop_assert_eq!(&again.attempts()[0].answer, &recorded);
            // And it is what the strict grammar reads: an older core can open the record.
            let snapshot = serde_json::to_string(&s).unwrap();
            prop_assert!(serde_json::from_str::<Session>(&snapshot).is_ok());
        }
    }

    #[test]
    fn a_wrong_word_stays_wrong_whatever_stands_around_it(
        given in "(dem|der|das|die|de|denn)",
        left in "[ ,;\"«»'.!?:]{0,3}",
        right in "[ ,;\"«»'.!?:]{0,3}",
        beside in prop::sample::select(vec!["", " Supermarkt", " heute"]),
    ) {
        let pack = word("Ich gehe in ___ Supermarkt.", &["den"]);
        let typed = format!("{left}{given}{beside}{right}");
        prop_assert!(submit(&pack, text(&typed)).0 != Got::Right, "{}", typed);
    }
}
