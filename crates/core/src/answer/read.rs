//! [`Expected::read`]: what a learner wrote, turned into what is graded and recorded.
//!
//! Grading itself ([`Expected::check`]) stays strict and is what a stored record is
//! recomputed with, so verdicts given before these rules never change. A host reads an
//! answer once, when it is submitted, and records what was read: an older core grades the
//! record the same way.

use super::formula::{self, Refused};
use super::text::{self, answer_ok};
use super::{Answer, AnswerError, Expected, NearMiss, normalize_text, number};
use crate::expr::{Expr, ExprError};

/// Characters nobody sees, which come along with pasted text.
pub(super) fn invisible(c: char) -> bool {
    matches!(
        c,
        '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}'
    )
}

impl Expected {
    /// The answer to grade and record for what was submitted to the task `prompt`. A form
    /// that is not graded (two readings of a number, unreadable input) is an error and no
    /// attempt. Reading what was read gives the same answer.
    pub fn read(&self, prompt: &str, answer: Answer) -> Result<Answer, AnswerError> {
        match answer {
            Answer::Typed { whole, text } => typed_number(whole, &text),
            Answer::Composite { parts } => {
                let parts = parts
                    .into_iter()
                    .map(|(name, a)| match a {
                        Answer::Typed { whole, text } => Ok((name, typed_number(whole, &text)?)),
                        other => Ok((name, other)),
                    })
                    .collect::<Result<_, AnswerError>>()?;
                Ok(Answer::Composite { parts })
            }
            Answer::Expression { text } if matches!(self, Expected::Expression { .. }) => {
                self.read_expression(&text)
            }
            Answer::Text { text } => self.read_text(prompt, text),
            other => Ok(other),
        }
    }

    fn read_expression(&self, typed: &str) -> Result<Answer, AnswerError> {
        let vars = self.var_names();
        let unreadable = |error| AnswerError::Expression { error };
        let written = match formula::rewrite(typed, &vars) {
            Ok(written) => written,
            Err(Refused::TwoReadings) => {
                return Err(AnswerError::NotAsked {
                    why: NearMiss::Separator,
                });
            }
            Err(Refused::Adjacent { at }) => {
                return Err(unreadable(ExprError::Syntax {
                    at,
                    expected: "an operator between two numbers",
                }));
            }
        };
        Expr::parse(&written.text, &vars).map_err(|e| unreadable(written.located(e)))?;
        Ok(Answer::Expression { text: written.text })
    }

    fn read_text(&self, prompt: &str, typed: String) -> Result<Answer, AnswerError> {
        let Expected::Text {
            accept,
            alt,
            lang,
            case_sensitive,
            ..
        } = self
        else {
            return Ok(Answer::Text { text: typed });
        };
        let contract = Contract {
            accept,
            alt,
            lang: lang.as_deref(),
            case_sensitive: *case_sensitive,
        };
        match contract.reading(prompt, &typed) {
            Ok(read) => Ok(Answer::Text {
                text: read.unwrap_or(typed),
            }),
            Err(why) => Err(AnswerError::NotAsked { why }),
        }
    }
}

fn typed_number(whole: bool, text: &str) -> Result<Answer, AnswerError> {
    let refused = |why| AnswerError::NotAsked { why };
    let digits = number::field(text, whole).map_err(refused)?;
    let unfit = if whole {
        NearMiss::Whole
    } else {
        NearMiss::Number
    };
    if whole {
        digits
            .parse::<i64>()
            .ok()
            .filter(|v| v.unsigned_abs() <= super::MAX_SAFE_INTEGER as u64)
            .map(|value| Answer::Integer { value })
    } else {
        digits.parse::<f64>().ok().and_then(Answer::numeric)
    }
    .ok_or_else(|| refused(unfit))
}

struct Contract<'a> {
    accept: &'a [String],
    alt: &'a [String],
    lang: Option<&'a str>,
    case_sensitive: bool,
}

/// A name from a program (`StopIteration`, `toString`): a capital inside a word that also
/// has small letters.
fn program_name(s: &str) -> bool {
    s.split(|c: char| !c.is_alphanumeric() && c != '_')
        .any(|w| w.chars().skip(1).any(char::is_uppercase) && w.chars().any(char::is_lowercase))
}

/// Without punctuation the answer does not carry itself. A mark glued to the front of a
/// word (`!x`, `.5`, `:3`) is part of it; a single quote goes only as a pair, so that
/// `students'` and `'s` stay. Without a natural language (`words`) the answer may be a
/// piece of a program, where quotes and `,` `;` `:` change it: `'5'`, `5,` and `1:` are not 5
/// and 1. They stay then.
fn peel(text: &str, words: bool) -> &str {
    let code = |c: char| !words && matches!(c, ',' | ';' | ':' | '"');
    let mut s = text.trim();
    loop {
        let before = s.len();
        s = s
            .trim_end_matches(|c| matches!(c, ',' | ';' | ':' | '.' | '!' | '?' | '"') && !code(c))
            .trim_end();
        let mut chars = s.chars();
        if let Some(first) = chars.next() {
            let glued = chars
                .next()
                .is_some_and(|c| c.is_alphanumeric() || c == '_');
            if !code(first)
                && (matches!(first, ',' | ';' | '"' | '¿' | '¡')
                    || (matches!(first, '.' | '!' | '?' | ':') && !glued))
            {
                s = s[first.len_utf8()..].trim_start();
            }
        }
        if words && let Some(inner) = s.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
            s = inner.trim();
        }
        if s.len() == before {
            break;
        }
    }
    if s.is_empty() { text } else { s }
}

/// A word as it is compared with a word of the prompt: letters and digits, in lower case.
fn key(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
}

/// The words before and after the one gap of a prompt (a run of two or more `_`). A word
/// the gap is part of (`geh___`) has no neighbour on that side. A note in brackets is not
/// part of the sentence: `ging gehen` is no answer to `Er ___ (gehen) nach Hause`.
fn neighbours(prompt: &str) -> Option<(Vec<String>, Vec<String>)> {
    // Marks of meaning (D-117): `[[m:word]]` is the word.
    let mut plain = prompt.replace("]]", "");
    for mark in ["m", "f", "n", "1", "2", "3"] {
        plain = plain.replace(&format!("[[{mark}:"), "");
    }
    let start = plain.find("__")?;
    let (before, rest) = plain.split_at(start);
    let after = rest.trim_start_matches('_');
    if after.contains("__") {
        return None;
    }
    let bracket = ['(', ')', '[', ']'];
    let before = before.rsplit(bracket).next().unwrap_or_default();
    let after = after.split(bracket).next().unwrap_or_default();
    let words = |s: &str| -> Vec<String> {
        s.split_whitespace()
            .map(key)
            .filter(|w| !w.is_empty())
            .collect()
    };
    let glued = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let before = if glued(before.chars().next_back()) {
        Vec::new()
    } else {
        words(before)
    };
    let after = if glued(after.chars().next()) {
        Vec::new()
    } else {
        words(after)
    };
    Some((before, after))
}

impl Contract<'_> {
    /// How the contract takes `text`; a program name in another case is asked again.
    fn grade(&self, text: &str) -> Result<bool, NearMiss> {
        let right = text::grade(self.accept, self.alt, self.lang, self.case_sensitive, text)?;
        if right && !self.case_sensitive {
            let exact = normalize_text(text, true);
            let forms = || self.accept.iter().map(|a| normalize_text(a, true));
            if !forms().any(|a| a == exact)
                && forms().any(|a| program_name(&a) && a.to_lowercase() == exact.to_lowercase())
            {
                return Err(NearMiss::Case);
            }
        }
        Ok(right)
    }

    /// `Ok(None)`: grade what was typed. `Ok(Some)`: it is right once stray punctuation or
    /// repeated words are taken away. `Err`: not an attempt.
    fn reading(&self, prompt: &str, typed: &str) -> Result<Option<String>, NearMiss> {
        if self.grade(typed)? {
            return Ok(None);
        }
        let visible: String = typed.chars().filter(|c| !invisible(*c)).collect();
        let shown = normalize_text(&visible, true);
        let bare = peel(&shown, self.lang.is_some());
        if answer_ok(bare) {
            match self.grade(bare) {
                Ok(true) => return Ok(Some(bare.to_owned())),
                Ok(false) => {}
                Err(why) => return Err(why),
            }
        }
        if let Some(rest) = self.without_neighbours(prompt, bare) {
            return Ok(Some(rest));
        }
        // ss for ß together with a small first letter is still a slip of spelling.
        let german = self.lang.is_some_and(|l| l == "de" || l.starts_with("de-"));
        let low = bare.to_lowercase();
        if german
            && self
                .accept
                .iter()
                .any(|a| text::written_out(&normalize_text(a, false), &low))
        {
            return Err(NearMiss::Spelling);
        }
        Ok(None)
    }

    /// The rest of `typed` when it repeats the words beside the gap and the rest is an
    /// accepted answer.
    fn without_neighbours(&self, prompt: &str, typed: &str) -> Option<String> {
        let (before, after) = neighbours(prompt)?;
        let words: Vec<&str> = typed.split_whitespace().collect();
        let keys: Vec<String> = words.iter().map(|w| key(w)).collect();
        let n = words.len();
        let heads: Vec<usize> = (0..n.min(before.len() + 1))
            .filter(|&k| keys[..k] == before[before.len() - k..])
            .collect();
        let tails: Vec<usize> = (0..n.min(after.len() + 1))
            .filter(|&m| keys[n - m..] == after[..m])
            .collect();
        heads.iter().find_map(|&k| {
            tails
                .iter()
                .filter(|&&m| k + m > 0 && k + m < n)
                .find_map(|&m| {
                    let rest = words[k..n - m].join(" ");
                    let rest = peel(&rest, self.lang.is_some());
                    (answer_ok(rest) && self.grade(rest) == Ok(true)).then(|| rest.to_owned())
                })
        })
    }
}
