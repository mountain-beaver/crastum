//! Typed text answers: how both sides are normalized, what makes a near miss and what a
//! text contract may hold. The one place of these rules.

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// Longest typed answer, accepted answer or alternative, in characters.
pub const MAX_TEXT_ANSWER_CHARS: usize = 200;
/// Longest `say` of a text contract, in characters.
pub const MAX_SAY_CHARS: usize = 160;
/// Most accepted answers of a text contract, and most alternatives.
pub const MAX_TEXT_FORMS: usize = 8;

/// Why a typed answer is neither right nor wrong: the learner gets another try and nothing
/// is recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NearMiss {
    /// Correct language, but not what was asked (an `alt` of the contract).
    Other,
    /// Only the case differs.
    Case,
    /// German: `ae`, `oe`, `ue` or `ss` typed for `ä`, `ö`, `ü` or `ß`.
    Spelling,
    /// A number with two readings (`1.000`, `100,000`).
    Separator,
    /// The number field holds no number.
    Number,
    /// The whole-number field holds no whole number.
    Whole,
}

/// The form two texts are compared in: NFC, one kind of quote, apostrophe and dash, single
/// spaces, no trailing `.!?`, `ё` as `е`, and lower case unless `case_sensitive`.
pub fn normalize_text(text: &str, case_sensitive: bool) -> String {
    let mapped: String = text
        .nfc()
        .map(|c| match c {
            '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}' | '\u{2032}' | '\u{2035}' | '`'
            | '\u{00B4}' | '\u{02BC}' | '\u{2039}' | '\u{203A}' => '\'',
            '\u{201C}' | '\u{201D}' | '\u{201E}' | '\u{201F}' | '\u{2033}' | '\u{00AB}'
            | '\u{00BB}' => '"',
            '\u{2010}'..='\u{2015}' | '\u{2212}' => '-',
            'ё' => 'е',
            'Ё' => 'Е',
            other => other,
        })
        .collect();
    let spaced = mapped.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = spaced.trim_end_matches(['.', '!', '?', ' ']);
    if case_sensitive {
        trimmed.to_owned()
    } else {
        trimmed.to_lowercase()
    }
}

/// Whether `needle` stands in `text` as whole words. Both are taken as they are: normalize
/// them first. An empty needle stands nowhere.
pub fn contains_whole_words(text: &str, needle: &str) -> bool {
    find_whole_words(text, needle, 0).is_some()
}

/// Where the first `needle` that stands in `text` as whole words at or after byte `from`
/// ends, as for [`contains_whole_words`].
pub fn find_whole_words(text: &str, needle: &str, from: usize) -> Option<usize> {
    let is_word = |c: char| c.is_alphanumeric() || is_combining_mark(c);
    let (first, last) = (needle.chars().next()?, needle.chars().next_back()?);
    text.char_indices()
        .map(|(i, _)| i)
        .filter(|&i| i >= from)
        .find(|&i| {
            let Some(rest) = text[i..].strip_prefix(needle) else {
                return false;
            };
            let before = text[..i].chars().next_back();
            !(is_word(first) && before.is_some_and(is_word))
                && !(is_word(last) && rest.chars().next().is_some_and(is_word))
        })
        .map(|i| i + needle.len())
}

/// Whether `given` is `accepted` with some of its umlauts or `ß` written out.
pub(super) fn written_out(accepted: &str, given: &str) -> bool {
    let mut rest = given;
    for c in accepted.chars() {
        if let Some(tail) = rest.strip_prefix(c) {
            rest = tail;
            continue;
        }
        let forms: &[&str] = match c {
            'ä' => &["ae"],
            'ö' => &["oe"],
            'ü' => &["ue"],
            'Ä' => &["Ae", "AE"],
            'Ö' => &["Oe", "OE"],
            'Ü' => &["Ue", "UE"],
            'ß' => &["ss"],
            'ẞ' => &["SS"],
            _ => &[],
        };
        match forms.iter().find_map(|f| rest.strip_prefix(f)) {
            Some(tail) => rest = tail,
            None => return false,
        }
    }
    rest.is_empty()
}

/// How a typed answer fits a contract: right, wrong, or a near miss. An accepted answer
/// always wins.
pub(super) fn grade(
    accept: &[String],
    alt: &[String],
    lang: Option<&str>,
    case_sensitive: bool,
    given: &str,
) -> Result<bool, NearMiss> {
    let typed = normalize_text(given, case_sensitive);
    let forms = |list: &[String]| -> Vec<String> {
        list.iter()
            .map(|s| normalize_text(s, case_sensitive))
            .collect()
    };
    let accepted = forms(accept);
    if accepted.contains(&typed) {
        return Ok(true);
    }
    if forms(alt).contains(&typed) {
        return Err(NearMiss::Other);
    }
    if case_sensitive {
        let folded = typed.to_lowercase();
        if accepted.iter().any(|a| a.to_lowercase() == folded) {
            return Err(NearMiss::Case);
        }
    }
    let german = lang.is_some_and(|l| l == "de" || l.starts_with("de-"));
    if german && accepted.iter().any(|a| written_out(a, &typed)) {
        return Err(NearMiss::Spelling);
    }
    Ok(false)
}

/// Which text of a contract breaks a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextField {
    Accept(usize),
    Alt(usize),
    Say,
    Lang,
}

/// The rule it breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextFault {
    Blank,
    TooLong { chars: usize, max: usize },
    Control,
    ListedTwice,
    SayReveals,
    Locale,
}

fn line_fault(s: &str, max: usize) -> Option<TextFault> {
    let chars = s.chars().count();
    if chars > max {
        Some(TextFault::TooLong { chars, max })
    } else if s.chars().any(char::is_control) {
        Some(TextFault::Control)
    } else if s.trim().is_empty() {
        Some(TextFault::Blank)
    } else {
        None
    }
}

/// Whether `text` can be a typed answer: within the limit, not blank, one line.
pub(super) fn answer_ok(text: &str) -> bool {
    line_fault(text, MAX_TEXT_ANSWER_CHARS).is_none()
}

/// Every broken rule of the texts of a contract. The number of entries is the caller's to
/// check; only the first [`MAX_TEXT_FORMS`] of each list are read.
pub(crate) fn contract_faults(
    accept: &[String],
    alt: &[String],
    say: &str,
    lang: Option<&str>,
    case_sensitive: bool,
) -> Vec<(TextField, TextFault)> {
    let mut out = Vec::new();
    // Normalized; a form that is blank after normalizing could never be typed.
    let check = |field: TextField, s: &str, out: &mut Vec<(TextField, TextFault)>| {
        if let Some(fault) = line_fault(s, MAX_TEXT_ANSWER_CHARS) {
            out.push((field, fault));
            return None;
        }
        let form = normalize_text(s, case_sensitive);
        if form.is_empty() {
            out.push((field, TextFault::Blank));
            return None;
        }
        Some(form)
    };
    let mut accepted: Vec<String> = Vec::new();
    for (i, s) in accept.iter().take(MAX_TEXT_FORMS).enumerate() {
        if let Some(form) = check(TextField::Accept(i), s, &mut out) {
            if accepted.contains(&form) {
                out.push((TextField::Accept(i), TextFault::ListedTwice));
            }
            accepted.push(form);
        }
    }
    for (i, s) in alt.iter().take(MAX_TEXT_FORMS).enumerate() {
        if let Some(form) = check(TextField::Alt(i), s, &mut out)
            && accepted.contains(&form)
        {
            out.push((TextField::Alt(i), TextFault::ListedTwice));
        }
    }
    if let Some(fault) = line_fault(say, MAX_SAY_CHARS) {
        out.push((TextField::Say, fault));
    } else {
        // Case does not hide an answer.
        let said = normalize_text(say, false);
        if accept
            .iter()
            .take(MAX_TEXT_FORMS)
            .filter(|a| a.chars().count() <= MAX_TEXT_ANSWER_CHARS)
            .any(|a| contains_whole_words(&said, &normalize_text(a, false)))
        {
            out.push((TextField::Say, TextFault::SayReveals));
        }
    }
    if lang.is_some_and(|l| !crate::pack::valid_locale(l)) {
        out.push((TextField::Lang, TextFault::Locale));
    }
    out
}
