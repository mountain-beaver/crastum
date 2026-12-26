//! What a model-written task (of a practice or of a lesson draft) must hold before it is
//! shown, beyond what atlas-core
//! checks of any pack: the number agrees with its calculation, the hint does not hold the
//! answer and no two options read the same. The task is untrusted: a field of the wrong
//! shape or over its limit is left to the pack check.

use std::collections::HashSet;

use atlas_core::answer::{
    MAX_OPTIONS, MAX_TEXT_ANSWER_CHARS, MAX_TEXT_FORMS, contains_whole_words, find_whole_words,
    normalize_text,
};
use atlas_core::expr::Expr;
use atlas_core::history::is_slip;
use atlas_core::rng::SplitMix64;
use serde_json::{Map, Value};

use super::MAX_EARLIER_CHARS;
use super::problems::Problems;
use crate::chat::learner::one_line;

/// Longest hint and option text read here: the pack check refuses longer ones.
const MAX_HINT_CHARS: usize = 2000;
const MAX_OPTION_TEXT_CHARS: usize = 500;

/// Checks one core task and takes `calc` out of its answer: a pack has no such field.
pub(crate) fn check_task(task: &mut Map<String, Value>, path: &str, out: &mut Problems) {
    let Some(answer) = task.get_mut("answer").and_then(Value::as_object_mut) else {
        return;
    };
    let kind = answer.get("kind").and_then(Value::as_str).unwrap_or("");
    if matches!(kind, "numeric" | "integer") {
        let calc = answer.remove("calc");
        match check_calc(answer, calc.as_ref()) {
            Err(code) => out.push(code, &format!("{path}/answer/calc")),
            // A tolerance of the wrong shape stays for the pack check.
            Ok(Some(abs_tol)) if answer.get("abs_tol").is_none_or(is_tolerance) => {
                answer.insert("abs_tol".into(), abs_tol.into());
            }
            Ok(_) => {}
        }
    }
    if kind_of(task) == Some("text") {
        keep_code_case(task);
    }
    let Some(answer) = task.get("answer").and_then(Value::as_object) else {
        return;
    };
    repeated_options(answer, path, out);
    let hint = task.get("hint").and_then(Value::as_str);
    if let Some(hint) = hint.filter(|h| within(h, MAX_HINT_CHARS))
        && reveals(hint, answer)
    {
        out.push("hint_reveals_answer", &format!("{path}/hint"));
    }
}

fn kind_of(task: &Map<String, Value>) -> Option<&str> {
    task.get("answer")?.get("kind")?.as_str()
}

/// A name as written in program code (`StopIteration`, `drop_low`): one word with a capital
/// inside it or an underscore between letters. `stopiteration` is another name there.
fn code_name(s: &str) -> bool {
    let s = s.trim();
    let b = s.as_bytes();
    !s.contains(char::is_whitespace)
        && (b
            .windows(2)
            .any(|w| w[0].is_ascii_lowercase() && w[1].is_ascii_uppercase())
            || (s.contains('_') && s.chars().any(|c| c.is_ascii_alphabetic())))
}

/// A typed answer that is a name from code is compared with its letter case, whatever the
/// model set. A wrong case is then "check the capitals", not a right answer.
fn keep_code_case(task: &mut Map<String, Value>) {
    let Some(answer) = task.get_mut("answer").and_then(Value::as_object_mut) else {
        return;
    };
    let accept = answer.get("accept").and_then(Value::as_array);
    if accept.is_some_and(|list| {
        list.iter()
            .take(MAX_TEXT_FORMS)
            .filter_map(Value::as_str)
            .any(|s| within(s, MAX_TEXT_ANSWER_CHARS) && code_name(s))
    }) {
        answer.insert("case_sensitive".into(), true.into());
    }
}

fn is_tolerance(v: &Value) -> bool {
    v.as_f64().is_some_and(|t| t >= 0.0)
}

fn within(s: &str, max_chars: usize) -> bool {
    s.chars().nth(max_chars).is_none()
}

/// How far two equal numbers may lie apart after a calculation in floating point.
fn noise(value: f64) -> f64 {
    let near = if value == 0.0 {
        1e-12
    } else {
        (1e-6 * value.abs()).min(1e-9)
    };
    near.max(8.0 * f64::EPSILON * value.abs())
}

/// Half a unit of the last decimal place written in `value` (0.0005 for 0.333); `None`
/// for a number without decimal places.
fn half_place(value: f64) -> Option<f64> {
    let written = format!("{value:e}");
    let (digits, exponent) = written.split_once('e')?;
    let decimals = digits.split_once('.').map_or(0, |(_, d)| d.len());
    let place = exponent.parse::<i32>().ok()? - i32::try_from(decimals).ok()?;
    (place < 0).then(|| 0.5 * 10f64.powi(place))
}

/// Checks the calculation of a number: it agrees with the value within the task's own
/// tolerance, or the value is the calculation rounded to the places it is written with.
/// Then the tolerance that also accepts the unrounded number is returned.
fn check_calc(
    answer: &Map<String, Value>,
    calc: Option<&Value>,
) -> Result<Option<f64>, &'static str> {
    let calc = calc.ok_or("calc_missing")?;
    let result = calc
        .as_str()
        .and_then(|c| Expr::parse(c, &[]).ok())
        .map(|e| e.eval(&[]))
        .filter(|r| r.is_finite())
        .ok_or("calc_invalid")?;
    let number = |name: &str| answer.get(name).and_then(Value::as_f64);
    // A missing or unreadable value is the pack check's to report.
    let Some(value) = number("value") else {
        return Ok(None);
    };
    let off = (result - value).abs();
    if off <= noise(value) {
        return Ok(None);
    }
    if answer.get("kind").and_then(Value::as_str) == Some("integer") {
        return Err("calc_mismatch");
    }
    let relative = number("rel_tol").unwrap_or(0.0) * value.abs();
    if off <= number("abs_tol").unwrap_or(0.0).max(relative) {
        return Ok(None);
    }
    // The last digits of a float: 0.125 is still half a place from 0.12.
    let rounded = half_place(value).map(|half| half * (1.0 + 1e-9));
    match rounded {
        Some(half) if off <= half => Ok(Some(half)),
        _ => Err("calc_mismatch"),
    }
}

/// `(index, key, text)` of the options or items of an answer.
fn texts<'a>(
    answer: &'a Map<String, Value>,
    list: &str,
) -> impl Iterator<Item = (usize, &'a str, &'a str)> {
    answer
        .get(list)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(MAX_OPTIONS)
        .enumerate()
        .filter_map(|(i, o)| {
            let text = o.get("text")?.as_str()?;
            within(text, MAX_OPTION_TEXT_CHARS).then_some((i, o.get("key")?.as_str()?, text))
        })
}

/// Two options that read the same leave more than one right answer, and two such items
/// more than one right order. Case is kept: `mW` and `MW` are different options.
fn repeated_options(answer: &Map<String, Value>, path: &str, out: &mut Problems) {
    let list = match answer.get("kind").and_then(Value::as_str) {
        Some("choice" | "multi_select") => "options",
        Some("sequence") => "items",
        _ => return,
    };
    let mut seen = HashSet::new();
    for (i, _, text) in texts(answer, list) {
        if !seen.insert(normalize_text(text, true)) {
            out.push(
                "same_option_text",
                &format!("{path}/answer/{list}/{i}/text"),
            );
        }
    }
}

/// Whether a hint can be searched for an option at all: a single letter is also a word.
fn telling(text: &str) -> bool {
    text.chars().any(|c| c.is_ascii_digit())
        || text.chars().filter(|c| c.is_alphabetic()).count() >= 2
}

/// The number an option is, with at most a sign, a currency, a degree or percent mark or
/// a unit of one letter around it. `2x` and `1/2` are no such numbers.
fn lone_number(text: &str) -> Option<f64> {
    let found = numbers(text);
    let [n] = found.as_slice() else {
        return None;
    };
    let mark = |c: char| c.is_whitespace() || "%‰°$€£¥₽".contains(c);
    let before = text[..n.start].trim_end_matches(['-', '+', '\u{2212}']);
    let after = &text[n.end..];
    let unit = after.trim_start_matches(mark);
    let spaced = unit.len() < after.len();
    let alone = unit.trim_end_matches(['.', '!', '?']).is_empty()
        || (spaced && unit.chars().count() == 1 && unit.chars().all(char::is_alphabetic));
    (before.chars().all(mark) && alone).then_some(n.value)
}

/// Where an option's text ends in a normalized hint, at or after byte `from`: a number as
/// a whole number, anything else as whole words.
fn find_option(hint: &str, text: &str, from: usize) -> Option<usize> {
    match lone_number(text) {
        Some(value) => numbers(hint)
            .into_iter()
            .find(|n| n.start >= from && (n.value - value).abs() <= noise(value))
            .map(|n| n.end),
        None => find_whole_words(hint, &normalize_text(text, false), from),
    }
}

fn keys<'a>(answer: &'a Map<String, Value>, field: &str) -> Vec<&'a str> {
    answer
        .get(field)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(MAX_OPTIONS)
        .filter_map(Value::as_str)
        .collect()
}

/// Whether the hint names every right option and no wrong one.
fn names_the_right_ones(hint: &str, answer: &Map<String, Value>) -> bool {
    let right = keys(answer, "correct");
    let mut missing: HashSet<&str> = right.iter().copied().collect();
    for (_, key, text) in texts(answer, "options") {
        if telling(text) && find_option(hint, text, 0).is_some() && !missing.remove(key) {
            return false;
        }
    }
    !right.is_empty() && missing.is_empty()
}

/// Whether the hint names every item, in the right order.
fn names_the_order(hint: &str, answer: &Map<String, Value>) -> bool {
    let items: Vec<(usize, &str, &str)> = texts(answer, "items").collect();
    let order = keys(answer, "order");
    let mut from = 0;
    !order.is_empty()
        && order.iter().all(|key| {
            let item = items.iter().find(|(_, k, _)| k == key);
            match item.and_then(|(_, _, text)| find_option(hint, text, from)) {
                Some(end) => {
                    from = end;
                    true
                }
                None => false,
            }
        })
}

fn reveals(hint: &str, answer: &Map<String, Value>) -> bool {
    let text = |name: &str| answer.get(name).and_then(Value::as_str);
    let plain = normalize_text(hint, false);
    match text("kind") {
        Some("text") => answer
            .get("accept")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .take(MAX_TEXT_FORMS)
            .filter_map(Value::as_str)
            .filter(|a| within(a, MAX_TEXT_ANSWER_CHARS))
            .any(|a| contains_whole_words(&plain, &normalize_text(a, false))),
        Some("numeric" | "integer") => {
            answer
                .get("value")
                .and_then(Value::as_f64)
                .is_some_and(|v| {
                    numbers(hint)
                        .iter()
                        .any(|n| (n.value - v).abs() <= noise(v))
                })
        }
        Some("choice") => texts(answer, "options")
            .filter(|(_, key, t)| text("correct") == Some(*key) && telling(t))
            .any(|(_, _, t)| find_option(&plain, t, 0).is_some()),
        Some("multi_select") => names_the_right_ones(&plain, answer),
        Some("sequence") => names_the_order(&plain, answer),
        Some("expression") => {
            let packed = |s: &str| normalize_text(s, true).replace(' ', "");
            text("expr")
                .filter(|e| within(e, MAX_HINT_CHARS))
                .map(packed)
                .is_some_and(|e| e.chars().count() >= 3 && packed(hint).contains(&e))
        }
        // True or false: half of all sentences would hold the answer.
        _ => false,
    }
}

/// A number written in a text and the bytes of its digits.
struct Number {
    start: usize,
    end: usize,
    value: f64,
}

/// The whole numbers written in a text, with a comma or a point as the decimal mark. A
/// minus belongs to a number only where it cannot be a subtraction, and digits right after
/// a letter belong to a name (`CO2`).
fn numbers(text: &str) -> Vec<Number> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let digit = |i: usize| chars.get(i).is_some_and(|(_, c)| c.is_ascii_digit());
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !digit(i) {
            i += 1;
            continue;
        }
        let minus = i > 0
            && matches!(chars[i - 1].1, '-' | '\u{2212}')
            && !(i > 1 && (chars[i - 2].1.is_alphanumeric() || chars[i - 2].1 == ')'));
        let named = i > 0 && chars[i - 1].1.is_alphabetic();
        let start = chars[i].0;
        let mut marks = 0;
        while digit(i) || (matches!(chars.get(i), Some((_, '.' | ','))) && digit(i + 1)) {
            marks += usize::from(!digit(i));
            i += 1;
        }
        if named {
            continue;
        }
        let run = &text[start..chars.get(i).map_or(text.len(), |(at, _)| *at)];
        // More than one mark is a list or a version, not one number.
        let parts: Vec<&str> = if marks > 1 {
            run.split(['.', ',']).collect()
        } else {
            vec![run]
        };
        let mut at = start;
        for (k, part) in parts.into_iter().enumerate() {
            if let Ok(n) = part.replace(',', ".").parse::<f64>() {
                out.push(Number {
                    start: at,
                    end: at + part.len(),
                    value: if minus && k == 0 { -n } else { n },
                });
            }
            at += part.len() + 1;
        }
    }
    out
}

/// The right option is told by its length when it is this much longer than the longest wrong
/// one, and by at least [`STANDS_OUT_CHARS`].
const STANDS_OUT_TIMES: f64 = 1.5;
const STANDS_OUT_CHARS: usize = 15;
/// Shortest answer looked for in its question: a shorter word (an article, a conjunction)
/// stands in most sentences without giving anything away.
const MIN_REVEALED_LETTERS: usize = 5;
/// Fewest words of a question that is compared by its share of common words, and that share.
const MIN_ALIKE_WORDS: usize = 6;
const ALIKE: f64 = 0.85;

/// What makes a single choice weaker without making it wrong: a right option that is told by
/// its length, and a wrong one without an explanation of its own.
pub(super) fn check_choice(task: &Map<String, Value>, path: &str, out: &mut Problems) {
    let Some(answer) = task.get("answer").and_then(Value::as_object) else {
        return;
    };
    if kind_of(task) != Some("choice") {
        return;
    }
    let correct = answer.get("correct").and_then(Value::as_str);
    let options: Vec<(usize, &str, &str)> = texts(answer, "options").collect();
    let Some(&(_, _, right)) = options.iter().find(|(_, key, _)| Some(*key) == correct) else {
        return;
    };
    let wrong = || options.iter().filter(|(_, key, _)| Some(*key) != correct);
    // Code and formulas are as long as they must be.
    let code = |t: &str| t.contains(['$', '`', '=', '{', '}', '(', ';', '\\', '\n']);
    let length = |t: &str| t.chars().count();
    let longest = wrong().map(|(_, _, t)| length(t)).max().unwrap_or(0);
    let right_length = length(right);
    if longest > 0
        && !options.iter().any(|(_, _, t)| code(t))
        && right_length as f64 >= STANDS_OUT_TIMES * longest as f64
        && right_length - longest >= STANDS_OUT_CHARS
    {
        out.push("right_option_stands_out", &format!("{path}/answer/options"));
    }
    let explained: HashSet<&str> = task
        .get("misconceptions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .flat_map(|m| keys_of(m.get("answers")))
        .collect();
    // A task holds no more than eight explanations.
    if options.len() <= 9 && wrong().any(|(_, key, _)| !explained.contains(key)) {
        out.push("option_without_reason", &format!("{path}/misconceptions"));
    }
}

/// Numbers the explanations without a rule of their own ("slip", "slip-2"): tags of one task
/// differ, and the model is not asked to count.
pub(super) fn number_slips(task: &mut Map<String, Value>) {
    let list = task.get_mut("misconceptions").and_then(Value::as_array_mut);
    let slips = list.into_iter().flatten().filter_map(|m| {
        let tag = m.get_mut("tag")?;
        is_slip(tag.as_str()?).then_some(tag)
    });
    for (i, tag) in slips.enumerate() {
        *tag = match i {
            0 => "slip".into(),
            _ => format!("slip-{}", i + 1).into(),
        };
    }
}

fn keys_of(list: Option<&Value>) -> impl Iterator<Item = &str> {
    list.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(MAX_OPTIONS)
        .filter_map(Value::as_str)
}

/// Words that offer answers to choose from: a right one among them is part of the question.
const OR_WORDS: [&str; 7] = ["or", "oder", "или", "либо", "o", "u", "ou"];

/// Whether a sentence with a gap holds its own answer: "The capital Paris is ___". Only a word
/// or phrase of a language (`lang`) is looked for: program code repeats its names. A word in
/// brackets or quotes is a given form ("Wir ___ (haben)"), and one beside a slash or an "or"
/// or in a list of short items is offered to choose from.
pub(super) fn prompt_reveals(prompt: &str, answer: Option<&Value>) -> bool {
    let Some(answer) = answer.and_then(Value::as_object) else {
        return false;
    };
    // "o" is an article there.
    let portuguese =
        (answer.get("lang").and_then(Value::as_str)).is_some_and(|l| l.starts_with("pt"));
    let word = answer.get("kind").and_then(Value::as_str) == Some("text")
        && answer.get("lang").is_some_and(Value::is_string);
    if !word || !prompt.contains("___") {
        return false;
    }
    let plain = normalize_text(prompt, false);
    keys_of(answer.get("accept"))
        .filter(|a| within(a, MAX_TEXT_ANSWER_CHARS))
        .map(|a| normalize_text(a, false))
        .filter(|a| a.chars().filter(|c| c.is_alphabetic()).count() >= MIN_REVEALED_LETTERS)
        .any(|a| {
            let mut from = 0;
            while let Some(end) = find_whole_words(&plain, &a, from) {
                let start = end.saturating_sub(a.len());
                if plain.get(start..end) != Some(a.as_str())
                    || !offered(&plain, start, end, portuguese)
                {
                    return true;
                }
                from = end;
            }
            false
        })
}

/// Whether the word at `start..end` stands in brackets or quotes, or among words to choose.
fn offered(plain: &str, start: usize, end: usize, portuguese: bool) -> bool {
    let (before, after) = (plain[..start].trim_end(), plain[end..].trim_start());
    let marks = [
        '(', ')', '[', ']', '/', '|', '"', '\'', '«', '»', '„', '“', '”', '‚', '‘', '’', '`',
    ];
    if before.ends_with(marks) || after.starts_with(marks) {
        return true;
    }
    // "Choose: weil, obwohl, trotzdem." At most three words on the other side of the comma.
    let stops = [',', ';', ':', '.', '!', '?', '\n'];
    let short = |s: &str| (1..=3).contains(&s.split_whitespace().count()) && !s.contains("___");
    let listed_after = after.strip_prefix(',').is_some_and(|rest| {
        let item = rest.split(stops).next().unwrap_or("");
        short(item) && rest.trim_end().len() > item.len()
    });
    let listed_before = (before.strip_suffix(','))
        .is_some_and(|rest| short(rest.rsplit(stops).next().unwrap_or("")))
        && (after.is_empty() || after.starts_with(stops));
    if listed_after || listed_before {
        return true;
    }
    let or = |w: &str| {
        let w = w.trim_matches(|c: char| !c.is_alphanumeric());
        OR_WORDS.contains(&w) && !(portuguese && w == "o")
    };
    before.split_whitespace().rev().take(3).any(or) || after.split_whitespace().take(3).any(or)
}

/// The words of a question without the marks around them; `x+2` stays one word.
fn question_words(s: &str) -> Vec<String> {
    let line = one_line(&atlas_core::marks::strip(s), MAX_EARLIER_CHARS);
    normalize_text(&line, false)
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| ".,:;!?…\"'«»„“”‚‘’()".contains(c)))
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Words that turn a statement round: a question with another count of them is another one.
const NOT_WORDS: [&str; 17] = [
    "not", "no", "never", "without", "не", "ни", "нет", "без", "nicht", "kein", "keine", "ohne",
    "nie", "sin", "nunca", "não", "sem",
];

/// Whether a question was asked in an earlier check: the same words, or in a longer one most
/// of them with the same numbers. Other numbers make another task, and so does a "not". Of two
/// questions cut at the limit the end is unknown, so they are never the same.
pub(super) fn asked_before(prompt: &str, earlier: &[String]) -> bool {
    let values = |words: &[String]| -> Vec<f64> {
        words
            .iter()
            .flat_map(|w| numbers(w).into_iter().map(|n| n.value))
            .collect()
    };
    let nots = |words: &[String]| {
        let not = |w: &&String| {
            NOT_WORDS.contains(&w.as_str()) || w.ends_with("n't") || w.ends_with("n’t")
        };
        words.iter().filter(not).count()
    };
    let new = question_words(prompt);
    let long = prompt.chars().nth(MAX_EARLIER_CHARS).is_some();
    earlier.iter().any(|q| {
        if long && q.ends_with('…') {
            return false;
        }
        let old = question_words(q);
        if new == old {
            return !new.is_empty();
        }
        if new.len().min(old.len()) < MIN_ALIKE_WORDS
            || values(&new) != values(&old)
            || nots(&new) != nots(&old)
        {
            return false;
        }
        let (a, b): (HashSet<&String>, HashSet<&String>) =
            (new.iter().collect(), old.iter().collect());
        let common = a.intersection(&b).count();
        common as f64 >= ALIKE * (a.len() + b.len() - common) as f64
    })
}

/// Openings of an option that speaks of the others, in the languages of the app.
const ABOUT_OTHERS: [&str; 27] = [
    "all of",
    "all options",
    "all answers",
    "none",
    "neither",
    "both",
    "any of",
    "все вариант",
    "все ответ",
    "все верн",
    "ничего из",
    "ни один из",
    "ни одно из",
    "ни одна из",
    "оба",
    "обе",
    "alle antworten",
    "alles",
    "nichts davon",
    "kein",
    "beide",
    "ningun",
    "amb",
    "todas las",
    "todo lo",
    "todas as",
    "nenhum",
];
/// Words inside an option that point at the others.
const POINTS_AWAY: [&str; 9] = [
    "above",
    "below",
    "перечисл",
    "выше",
    "genannt",
    "oben",
    "anterior",
    "acima",
    "tudo o",
];
/// Beginnings of words that name an option by the letter or number after them.
const OPTION_WORDS: [&str; 10] = [
    "option",
    "answer",
    "вариант",
    "ответ",
    "antwort",
    "opcion",
    "opç",
    "opco",
    "respuesta",
    "resposta",
];

/// Whether the order of the options means something: one speaks of the others or of their
/// places, or they are numbers that rise or fall.
fn order_matters(options: &[(usize, &str, &str)]) -> bool {
    let plain: Vec<String> = options
        .iter()
        .map(|(_, _, t)| {
            normalize_text(t, false)
                .replace('ú', "u")
                .replace('ó', "o")
                .replace('ё', "е")
        })
        .collect();
    let about = plain.iter().any(|t| {
        // "A and B", "1 oder 3": at least two places and short words between them.
        let long: Vec<usize> = t
            .split_whitespace()
            .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
            .map(|w| w.chars().count())
            .collect();
        let places = long.iter().filter(|n| **n == 1).count() > 1 && long.iter().all(|n| *n <= 4);
        let words: Vec<&str> = t.split_whitespace().collect();
        let named = words.windows(2).any(|w| {
            let place = w[1].trim_matches(|c: char| !c.is_alphanumeric());
            OPTION_WORDS.iter().any(|o| w[0].starts_with(o)) && place.chars().count() == 1
        });
        places
            || named
            || ABOUT_OTHERS.iter().any(|o| t.starts_with(o))
            || POINTS_AWAY.iter().any(|o| t.contains(o))
    });
    if about {
        return true;
    }
    // One number each, and the same words around it: "2 A", "4 A", "8 A".
    let mut around: Option<String> = None;
    let mut values = Vec::new();
    for text in &plain {
        let found = numbers(text);
        let [n] = found.as_slice() else {
            return false;
        };
        let rest = format!("{}#{}", &text[..n.start], &text[n.end..]);
        if around.get_or_insert_with(|| rest.clone()) != &rest {
            return false;
        }
        values.push(n.value);
    }
    values.len() > 2 && (values.is_sorted() || values.iter().rev().is_sorted())
}

/// Puts the options of a task and of its variants in an order drawn from the pack's and the
/// task's id, so that the place of the right one says nothing (a model likes some places
/// better). The order is stored in the pack: every device shows the same one. Answers name
/// options by their keys, so nothing else changes.
pub(super) fn mix_options(task: &mut Map<String, Value>, pack_id: &str) {
    let id = task
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    mix_answer(task, &format!("{pack_id}/{id}/0"));
    let variants = task.get_mut("variants").and_then(Value::as_array_mut);
    for (i, v) in variants.into_iter().flatten().enumerate() {
        if let Some(v) = v.as_object_mut() {
            mix_answer(v, &format!("{pack_id}/{id}/{}", i + 1));
        }
    }
}

fn mix_answer(task: &mut Map<String, Value>, name: &str) {
    let Some(answer) = task.get_mut("answer").and_then(Value::as_object_mut) else {
        return;
    };
    let kind = answer.get("kind").and_then(Value::as_str);
    if !matches!(kind, Some("choice" | "multi_select")) {
        return;
    }
    let options: Vec<(usize, &str, &str)> = texts(answer, "options").collect();
    if order_matters(&options) {
        return;
    }
    // FNV-1a: the same on every platform and in every release.
    let seed = name.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    if let Some(list) = answer.get_mut("options").and_then(Value::as_array_mut) {
        SplitMix64::new(seed).shuffle(list);
    }
}

/// The rule of a code of this module, as told to the model.
pub(crate) fn task_rule(code: &str) -> Option<&'static str> {
    Some(match code {
        "calc_missing" => {
            "A numeric or integer answer carries \"calc\": an arithmetic expression without variables that gives the value."
        }
        "calc_invalid" => {
            "\"calc\" is a text of numbers, pi, e, + - * / ^, parentheses and sqrt abs exp ln sin cos tan, with no variables, and it gives a finite number."
        }
        "calc_mismatch" => {
            "\"calc\" and \"value\" disagree. Compute again: an integer must be exact; a number must be within the task's own \"abs_tol\" or \"rel_tol\", or be \"calc\" rounded to the decimal places written in \"value\"."
        }
        "hint_reveals_answer" => {
            "The hint holds the answer. Point the way without the accepted word, the number, the right options, the right order or the expression."
        }
        "same_option_text" => {
            "The options or items of a task read differently, so that exactly one answer is right."
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_tokens_take_both_decimal_marks_and_only_a_unary_minus() {
        let read = |s: &str| numbers(s).iter().map(|n| n.value).collect::<Vec<_>>();
        assert_eq!(read("take 0,75 or 0.75."), [0.75, 0.75]);
        assert_eq!(read("-5, then (−2) and 10-3"), [-5.0, -2.0, 10.0, 3.0]);
        assert_eq!(read("x-1 and 1,2,3"), [1.0, 1.0, 2.0, 3.0]);
        assert_eq!(read("C6H12O6 and x1 = 7m"), [7.0]);
        assert_eq!(read("no digits"), Vec::<f64>::new());
    }

    #[test]
    fn a_number_knows_its_place_in_the_text() {
        let text = "é 1,2,3 and −4.5 m";
        let found: Vec<&str> = numbers(text)
            .iter()
            .map(|n| &text[n.start..n.end])
            .collect();
        assert_eq!(found, ["1", "2", "3", "4.5"]);
    }

    #[test]
    fn half_a_place_is_that_of_the_last_written_decimal() {
        for (value, half) in [
            (0.333, 5e-4),
            (-2.5, 0.05),
            (1.602e-19, 5e-23),
            (1200.25, 5e-3),
        ] {
            let got = half_place(value).unwrap();
            assert!((got - half).abs() <= half * 1e-9, "{value}: {got}");
        }
        for whole in [0.0, 3.0, 100.0, 1e12] {
            assert_eq!(half_place(whole), None, "{whole}");
        }
    }

    #[test]
    fn an_option_is_a_number_only_when_nothing_else_is_said() {
        for (text, value) in [
            ("42", 42.0),
            ("-3", -3.0),
            ("$5", 5.0),
            ("0,5 %", 0.5),
            ("20 °C", 20.0),
            ("4 m", 4.0),
        ] {
            assert_eq!(lone_number(text), Some(value), "{text}");
        }
        for text in ["1/2", "2x", "x > 3", "3 or 4", "", "4 m s", "x-3"] {
            assert_eq!(lone_number(text), None, "{text}");
        }
    }
}
