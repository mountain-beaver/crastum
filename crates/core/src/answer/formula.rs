//! A learner's expression rewritten into the strict grammar of [`crate::expr`]: school
//! signs, decimal commas, grouped digits and a leading `y =`. Only what a learner submits
//! goes through here: keys and records stay in the strict grammar.

use super::number::{self, Reading, is_apostrophe_mark, is_space_mark};
use crate::expr::{self, ExprError};

/// The rewritten text and, for each of its characters, where it stood in the typed one.
pub(super) struct Rewritten {
    pub text: String,
    at: Vec<usize>,
    typed_len: usize,
}

impl Rewritten {
    fn push(&mut self, s: &str, at: usize) {
        for c in s.chars() {
            self.text.push(c);
            self.at.push(at);
        }
    }

    /// A position in the rewritten text as a position in the typed one.
    fn origin(&self, at: usize) -> usize {
        self.at.get(at).copied().unwrap_or(self.typed_len)
    }

    /// The error of the rewritten text, pointing into what was typed.
    pub(super) fn located(&self, error: ExprError) -> ExprError {
        let mut error = error;
        match &mut error {
            ExprError::ForbiddenToken { at, .. }
            | ExprError::UnknownName { at, .. }
            | ExprError::Syntax { at, .. }
            | ExprError::BadNumber { at } => *at = self.origin(*at),
            ExprError::Empty
            | ExprError::TooLong { .. }
            | ExprError::TooDeep { .. }
            | ExprError::TooComplex { .. } => {}
        }
        error
    }
}

/// Why a typed expression is not rewritten.
pub(super) enum Refused {
    /// A number with two readings.
    TwoReadings,
    /// Two numbers side by side (`2 1/2`, `10 00`): not a product.
    Adjacent { at: usize },
}

fn word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn superscript(c: char) -> Option<char> {
    Some(match c {
        '⁰' => '0',
        '¹' => '1',
        '²' => '2',
        '³' => '3',
        '⁴' => '4',
        '⁵' => '5',
        '⁶' => '6',
        '⁷' => '7',
        '⁸' => '8',
        '⁹' => '9',
        'ⁿ' => 'n',
        '⁻' => '-',
        _ => return None,
    })
}

fn skip_blank(c: &[char], mut i: usize) -> usize {
    while c.get(i).is_some_and(|c| c.is_whitespace()) {
        i += 1;
    }
    i
}

/// Where the expression starts: after `y =` or `f(x) =`, when the letter is neither a
/// variable nor a constant, else at the start.
fn after_name(c: &[char], vars: &[&str]) -> usize {
    let mut i = skip_blank(c, 0);
    let Some(name) = c.get(i).filter(|c| c.is_ascii_alphabetic()) else {
        return 0;
    };
    let name = name.to_string();
    if vars.contains(&name.as_str()) || expr::is_reserved(&name) {
        return 0;
    }
    i = skip_blank(c, i + 1);
    if c.get(i) == Some(&'(') {
        let start = skip_blank(c, i + 1);
        let mut end = start;
        while c.get(end).is_some_and(|c| word(*c)) {
            end += 1;
        }
        let argument: String = c[start..end].iter().collect();
        i = skip_blank(c, end);
        if !vars.contains(&argument.as_str()) || c.get(i) != Some(&')') {
            return 0;
        }
        i = skip_blank(c, i + 1);
    }
    if c.get(i) == Some(&'=') { i + 1 } else { 0 }
}

/// Where the number that starts at `i` ends: digits, marks between digits, groups of
/// three after a space or apostrophe (not in an exponent) and a final point.
fn number_end(c: &[char], i: usize, exponent: bool) -> usize {
    let digit = |i: usize| c.get(i).is_some_and(char::is_ascii_digit);
    let skip = |mut i: usize| {
        while digit(i) {
            i += 1;
        }
        i
    };
    let mut end = skip(i);
    let leads = !exponent && end - i <= 3 && c[i] != '0';
    let mut grouping = leads;
    while let Some(&mark) = c.get(end) {
        let grouped = (is_space_mark(mark) || is_apostrophe_mark(mark))
            && grouping
            && (1..=3).all(|k| digit(end + k))
            && !digit(end + 4);
        if matches!(mark, '.' | ',') && digit(end + 1) {
            grouping = false;
            end = skip(end + 1);
        } else if grouped {
            end += 4;
        } else {
            if mark == '.' {
                end += 1;
            }
            break;
        }
    }
    end
}

/// Whether what follows `end` makes `1.000e3` scientific, so it has one reading.
fn exponent_follows(c: &[char], end: usize) -> bool {
    let digit = |i: usize| c.get(i).is_some_and(char::is_ascii_digit);
    matches!(c.get(end), Some('e' | 'E'))
        && (digit(end + 1) || (matches!(c.get(end + 1), Some('+' | '-')) && digit(end + 2)))
}

/// Writes the number at `i` in the strict form; returns where it ends.
fn number(out: &mut Rewritten, c: &[char], i: usize) -> Result<usize, Refused> {
    let before = c[..i].iter().rev().find(|c| !c.is_whitespace());
    let end = number_end(c, i, before == Some(&'^'));
    let written: String = c[i..end].iter().collect();
    let last = out.text.trim_end().chars().next_back();
    let spaced = out.text.ends_with(char::is_whitespace);
    if spaced && last.is_some_and(|c| c.is_ascii_digit() || c == '.') {
        return Err(Refused::Adjacent { at: i });
    }
    match number::read(&written) {
        Reading::One(n) => out.push(&n, i),
        Reading::Two if exponent_follows(c, end) => out.push(&written.replace(',', "."), i),
        Reading::Two => return Err(Refused::TwoReadings),
        // Left for the grammar to refuse.
        Reading::None => out.push(&written, i),
    }
    Ok(end)
}

/// Writes the run of superscripts at `i` as a power; returns where it ends.
fn power(out: &mut Rewritten, c: &[char], mut i: usize) -> usize {
    out.push("^", i);
    while let Some(d) = c.get(i).copied().and_then(superscript) {
        out.push(&d.to_string(), i);
        i += 1;
    }
    if c.get(i).is_some_and(|c| word(*c) || *c == '.') {
        out.push(" ", i);
    }
    i
}

/// Rewrites `typed` for the grammar with the variables `vars`. Linear.
pub(super) fn rewrite(typed: &str, vars: &[&str]) -> Result<Rewritten, Refused> {
    let c: Vec<char> = typed.chars().collect();
    let mut out = Rewritten {
        text: String::new(),
        at: Vec::new(),
        typed_len: c.len(),
    };
    let mut i = after_name(&c, vars);
    while i < c.len() {
        let ch = c[i];
        let starts_number = ch.is_ascii_digit()
            && !i
                .checked_sub(1)
                .is_some_and(|p| word(c[p]) || matches!(c[p], '.' | ','));
        if starts_number {
            i = number(&mut out, &c, i)?;
            continue;
        }
        if superscript(ch).is_some() {
            i = power(&mut out, &c, i);
            continue;
        }
        match ch {
            '×' | '·' | '∙' | '⋅' => out.push("*", i),
            '−' | '–' => out.push("-", i),
            '÷' | ':' => out.push("/", i),
            'π' => {
                if out.text.ends_with(word) {
                    out.push(" ", i);
                }
                out.push("pi", i);
                if c.get(i + 1).is_some_and(|c| word(*c)) {
                    out.push(" ", i);
                }
            }
            c if super::read::invisible(c) => {}
            c if is_space_mark(c) || c.is_whitespace() => out.push(" ", i),
            other => out.push(&other.to_string(), i),
        }
        i += 1;
    }
    // Blanks at the ends carry nothing; positions stay those of the characters kept.
    let lead = out.text.len() - out.text.trim_start().len();
    out.at.drain(..lead);
    out.text = out.text.trim().to_owned();
    Ok(out)
}
