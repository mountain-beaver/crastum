//! A number as a person writes it: digits grouped in threes, a decimal point or comma.
//! The one place of this rule, for number fields and for the numbers in an expression.

use super::NearMiss;

/// What a written number without a sign says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Reading {
    /// One reading: digits, with `.` before the decimals.
    One(String),
    /// `1.000` or `100,000`: a thousand or a decimal. Never chosen for the learner.
    Two,
    /// Not a number.
    None,
}

/// A space a person or a phone puts between groups of digits (space, no-break, figure,
/// thin and narrow no-break space).
pub(super) fn is_space_mark(c: char) -> bool {
    matches!(c, ' ' | '\u{a0}' | '\u{2007}' | '\u{2009}' | '\u{202f}')
}

pub(super) fn is_apostrophe_mark(c: char) -> bool {
    matches!(c, '\'' | '\u{2019}' | '\u{02bc}')
}

fn digits(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_digit())
}

/// The first group of a grouped number: 1 to 3 digits that do not start with 0.
fn leading_group(s: &str) -> bool {
    (1..=3).contains(&s.len()) && digits(s) && !s.starts_with('0')
}

fn group(s: &str) -> bool {
    s.len() == 3 && digits(s)
}

fn joined(whole: &str, fraction: &str) -> Reading {
    if digits(whole) && digits(fraction) && !(whole.is_empty() && fraction.is_empty()) {
        Reading::One(format!("{whole}.{fraction}"))
    } else {
        Reading::None
    }
}

/// Reads digits grouped by spaces or apostrophes (one kind only), then maybe decimals.
fn spaced(text: &str, mark: char) -> Reading {
    let (grouped, fraction) = match text.find(['.', ',']) {
        Some(i) => (&text[..i], Some(&text[i + 1..])),
        None => (text, None),
    };
    let mut parts = grouped.split(mark);
    let head = parts.next().unwrap_or_default();
    let mut whole = head.to_owned();
    for part in parts {
        if !group(part) {
            return Reading::None;
        }
        whole.push_str(part);
    }
    if !leading_group(head) {
        return Reading::None;
    }
    match fraction {
        Some(f) => joined(&whole, f),
        None => Reading::One(whole),
    }
}

/// Reads digits with `.` and `,` only.
fn punctuated(text: &str) -> Reading {
    let marks: Vec<(usize, char)> = text
        .match_indices(['.', ','])
        .filter_map(|(i, s)| Some((i, s.chars().next()?)))
        .collect();
    let Some(&(first_at, first)) = marks.first() else {
        return if !text.is_empty() && digits(text) {
            Reading::One(text.to_owned())
        } else {
            Reading::None
        };
    };
    if marks.len() == 1 {
        let (whole, fraction) = (&text[..first_at], &text[first_at + 1..]);
        return if leading_group(whole) && group(fraction) {
            Reading::Two
        } else {
            joined(whole, fraction)
        };
    }
    // Several marks: groups of three by one mark, then maybe decimals after the other.
    let &(last_at, last) = marks.last().unwrap_or(&(first_at, first));
    let (grouped, fraction) = if last == first {
        (text, None)
    } else {
        (&text[..last_at], Some(&text[last_at + 1..]))
    };
    let mut parts = grouped.split(first);
    let head = parts.next().unwrap_or_default();
    let mut whole = head.to_owned();
    for part in parts {
        if !group(part) {
            return Reading::None;
        }
        whole.push_str(part);
    }
    if !leading_group(head) {
        return Reading::None;
    }
    match fraction {
        Some(f) => joined(&whole, f),
        None => Reading::One(whole),
    }
}

/// Reads a number without a sign. Linear in the length of `text`.
pub(super) fn read(text: &str) -> Reading {
    let plain: String = text
        .chars()
        .map(|c| match c {
            c if is_space_mark(c) => ' ',
            c if is_apostrophe_mark(c) => '\'',
            other => other,
        })
        .collect();
    let spaces = plain.contains(' ');
    let apostrophes = plain.contains('\'');
    match (spaces, apostrophes) {
        (true, true) => Reading::None,
        (true, false) => spaced(&plain, ' '),
        (false, true) => spaced(&plain, '\''),
        (false, false) => punctuated(&plain),
    }
}

/// The value of a number field. `whole` asks for an integer field.
pub(super) fn field(text: &str, whole: bool) -> Result<String, NearMiss> {
    let unreadable = if whole {
        NearMiss::Whole
    } else {
        NearMiss::Number
    };
    let text: String = text
        .chars()
        .filter(|c| !super::read::invisible(*c))
        .collect();
    let text = text.trim();
    let (sign, body) = match text.strip_prefix(['-', '\u{2212}', '\u{2013}']) {
        Some(rest) => ("-", rest),
        None => ("", text.strip_prefix('+').unwrap_or(text)),
    };
    if body != body.trim() {
        return Err(unreadable);
    }
    match read(body) {
        Reading::Two => Err(NearMiss::Separator),
        Reading::None => Err(unreadable),
        Reading::One(n) if whole && n.contains('.') => Err(unreadable),
        Reading::One(n) => Ok(format!("{sign}{n}")),
    }
}
