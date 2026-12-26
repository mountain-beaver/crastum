//! Links of meaning (D-117) in a model-written check task. The marks `[[1:words]]`,
//! `\hl{1}{..}` and the German genders `[[m:..]]` belong only to the explanation shown after
//! the answer: everywhere else they are removed (the words stay) before any other check, so
//! that they neither give a hint away nor break an answer comparison.
//!
//! The syntax is the one `ui/src/lib/ui/meaning.ts` reads. The text is untrusted: one pass,
//! and an opener that only appears once another was removed is removed too.

use serde_json::{Map, Value};

/// Most link colours of one explanation.
const MAX_EXPLANATION_LINKS: usize = 2;
/// Longest number group of `\hl{..}`, in bytes.
const MAX_GROUP_BYTES: usize = 20;
/// Longest TeX command looked for before a removed `\hl`, in bytes.
const MAX_COMMAND_BYTES: usize = 32;
/// Fields that are shown only after the learner has answered.
const EXPLANATIONS: [&str; 2] = ["repair", "sample_answer"];

/// An opened mark that waits for its end.
enum Open {
    /// `[[x:` waits for `]]`; `from` is the length of the output after the opener.
    Word { keep: bool, code: bool, from: usize },
    /// `\hl{n}{` waits for its closing brace.
    Formula {
        keep: bool,
        braced: bool,
        depth: usize,
    },
}

/// The bytes of closed inline code spans: a run of backticks closes at the next run of the
/// same length.
fn code_mask(s: &str) -> Vec<bool> {
    let b = s.as_bytes();
    let mut mask = vec![false; b.len()];
    let mut runs = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let from = i;
        while i < b.len() && b[i] == b'`' {
            i += 1;
        }
        if i > from {
            runs.push((from, i - from));
        } else {
            i += 1;
        }
    }
    // For each run the next one of its length, found from the back.
    let mut next = vec![None; runs.len()];
    let mut last = std::collections::HashMap::new();
    for (k, (_, len)) in runs.iter().enumerate().rev() {
        next[k] = last.insert(*len, k);
    }
    let mut k = 0;
    while k < runs.len() {
        match next[k] {
            Some(close) => {
                mask[runs[k].0..runs[close].0 + runs[close].1].fill(true);
                k = close + 1;
            }
            None => k += 1,
        }
    }
    mask
}

/// The kind of a `[[x:` opener at the end of `out`.
fn word_opener(out: &str) -> Option<char> {
    match out.as_bytes() {
        [.., b'[', b'[', k @ (b'1'..=b'9' | b'm' | b'f' | b'n'), b':'] => Some(char::from(*k)),
        _ => None,
    }
}

/// Where the `\hl{n}{` at the end of `out` starts, and its number.
fn formula_opener(out: &str) -> Option<(usize, &str)> {
    let space = [' ', '\t'];
    let group = out
        .strip_suffix('{')?
        .trim_end_matches(space)
        .strip_suffix('}')?;
    let at = group
        .bytes()
        .rev()
        .take(MAX_GROUP_BYTES + 1)
        .position(|c| matches!(c, b'{' | b'}' | b'[' | b']' | b'\n'))?;
    let open = group.len() - 1 - at;
    if group.as_bytes()[open] != b'{' {
        return None;
    }
    let head = group[..open].trim_end_matches(space).strip_suffix("\\hl")?;
    Some((head.len(), group[open + 1..].trim()))
}

/// Whether `s` ends with a TeX command (`\alpha`).
fn ends_with_command(s: &str) -> bool {
    let letters = s
        .bytes()
        .rev()
        .take(MAX_COMMAND_BYTES)
        .take_while(u8::is_ascii_alphabetic)
        .count();
    letters > 0 && s[..s.len() - letters].ends_with('\\')
}

/// TeX would bind the words differently without the braces the mark made (`x^\hl{1}{2k}`).
fn needs_brace(before: &str) -> bool {
    let before = before.trim_end_matches(' ');
    before.ends_with(['^', '_', '}']) || ends_with_command(before)
}

struct Scan<'a, F> {
    out: String,
    open: Vec<Open>,
    keep: &'a mut F,
}

impl<F: FnMut(char) -> bool> Scan<'_, F> {
    fn colon(&mut self, code: bool) {
        let Some(kind) = word_opener(&self.out) else {
            return;
        };
        // In inline code only a gender mark is a mark: `[[1:2]]` there is real code.
        if code && !matches!(kind, 'm' | 'f' | 'n') {
            return;
        }
        let keep = (self.keep)(kind);
        if !keep {
            self.out.truncate(self.out.len() - 4);
        }
        let from = self.out.len();
        self.open.push(Open::Word { keep, code, from });
    }

    fn bracket(&mut self, here: bool) {
        if let Some(Open::Word { keep, code, from }) = self.open.last()
            && *code == here
            && self.out.ends_with("]]")
            && self.out.len() >= from + 2
        {
            if !keep {
                self.out.truncate(self.out.len() - 2);
            }
            self.open.pop();
        }
    }

    fn open_brace(&mut self, code: bool) {
        if code {
            return;
        }
        let mut marked = false;
        // Removing one opener may put the brace right after another one.
        while let Some((at, number)) = formula_opener(&self.out) {
            let kind = match number {
                "1" => '1',
                "2" => '2',
                "3" => '3',
                _ => '0',
            };
            let keep = (self.keep)(kind);
            let braced = !keep && needs_brace(&self.out[..at]);
            if !keep {
                self.out.truncate(at);
                if braced {
                    self.out.push('{');
                }
            }
            self.open.push(Open::Formula {
                keep,
                braced,
                depth: 0,
            });
            marked = true;
            if keep {
                break;
            }
        }
        if !marked && let Some(Open::Formula { depth, .. }) = self.open.last_mut() {
            *depth += 1;
        }
    }

    fn close_brace(&mut self, code: bool, next: Option<char>) {
        if code {
            return;
        }
        let Some(Open::Formula {
            keep,
            braced,
            depth,
        }) = self.open.last_mut()
        else {
            return;
        };
        if *depth > 0 {
            *depth -= 1;
            return;
        }
        if !*keep {
            self.out.pop();
            if *braced {
                self.out.push('}');
            } else if next.is_some_and(char::is_alphabetic) && ends_with_command(&self.out) {
                self.out.push(' ');
            }
        }
        self.open.pop();
    }
}

/// `text` without the marks `keep` refuses (`'1'..='9'`, `'m'`, `'f'`, `'n'`; `'0'` for a
/// `\hl` with no number of a link). The words of a removed mark stay.
fn rewrite(text: &str, keep: &mut impl FnMut(char) -> bool) -> String {
    if !text.contains("[[") && !text.contains("\\hl") {
        return text.to_owned();
    }
    let mask = code_mask(text);
    let mut scan = Scan {
        out: String::with_capacity(text.len()),
        open: Vec::new(),
        keep,
    };
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        scan.out.push(c);
        match c {
            ':' => scan.colon(mask[at]),
            ']' => scan.bracket(mask[at]),
            '{' => scan.open_brace(mask[at]),
            '}' => scan.close_brace(mask[at], chars.peek().map(|&(_, n)| n)),
            _ => {}
        }
    }
    for open in &scan.open {
        if matches!(open, Open::Formula { braced: true, .. }) {
            scan.out.push('}');
        }
    }
    scan.out
}

/// The words only.
pub fn strip(text: &str) -> String {
    rewrite(text, &mut |_| false)
}

/// An explanation: genders stay, and at most two link numbers (the first two).
pub fn explanation(text: &str) -> String {
    let mut links: Vec<char> = Vec::new();
    rewrite(text, &mut |kind| match kind {
        'm' | 'f' | 'n' => true,
        '1'..='3' => {
            let seen = links.contains(&kind);
            let room = !seen && links.len() < MAX_EXPLANATION_LINKS;
            if room {
                links.push(kind);
            }
            seen || room
        }
        _ => false,
    })
}

fn clean_value(value: &mut Value, explains: bool) {
    match value {
        Value::String(s) => *s = if explains { explanation(s) } else { strip(s) },
        Value::Array(items) => {
            for item in items {
                clean_value(item, explains);
            }
        }
        Value::Object(map) => clean_fields(map),
        _ => {}
    }
}

/// Every string of a task or a reply with tasks, by the field it is in. The depth is
/// bounded by the caller's JSON check.
pub fn clean_fields(map: &mut Map<String, Value>) {
    for (key, value) in map {
        clean_value(value, EXPLANATIONS.contains(&key.as_str()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn marks_are_removed_and_their_words_stay() {
        for (marked, plain) in [
            ("", ""),
            ("no marks", "no marks"),
            ("the [[1:slope]] of it", "the slope of it"),
            ("[[2:a]] and [[2:a]]", "a and a"),
            (
                "[[m:der Tisch]] [[f:die Uhr]] [[n:das Buch]]",
                "der Tisch die Uhr das Buch",
            ),
            ("[[9:x]]", "x"),
            ("$y=\\hl{1}{2}x+\\hl{2}{3}$", "$y=2x+3$"),
            (
                "$\\hl{3}{I}=\\frac{\\hl{1}{U}}{\\hl{2}{R}}$",
                "$I=\\frac{U}{R}$",
            ),
            ("\\hl { 1 } {a{b}c}", "a{b}c"),
            // TeX keeps its binding.
            ("x^\\hl{1}{2k}", "x^{2k}"),
            ("\\sqrt\\hl{1}{ab}", "\\sqrt{ab}"),
            ("$\\hl{1}{\\alpha}x$", "$\\alpha x$"),
            // Broken marks lose the opener only.
            ("[[1:open", "open"),
            ("\\hl{1}{open", "open"),
            ("\\hl{7}{x}", "x"),
            // Not marks.
            ("[[1,2],[3,4]]", "[[1,2],[3,4]]"),
            ("a[i]] [x] {y}", "a[i]] [x] {y}"),
            // In inline code a link mark is real code, a gender mark is not.
            ("`m[[1:2]]` and `[[m:der]]`", "`m[[1:2]]` and `der`"),
            ("[[1:`total`]]", "`total`"),
            // A lone backtick opens no code.
            ("` [[1:x]]", "` x"),
        ] {
            assert_eq!(strip(marked), plain, "{marked}");
        }
    }

    #[test]
    fn no_opener_survives_hostile_nesting() {
        for hostile in [
            "[[[[1:1:x]]]]",
            "[[[[2:]]1:x]]",
            "[[1:[[2:[[3:deep]]]]]]",
            "\\hl{2}\\hl{1}{{x}}",
            "\\h[[1:]]l{1}{x}",
            "\\hl{1}[[1:]]{x}",
        ] {
            let plain = strip(hostile);
            assert!(
                !plain.contains("[[1:") && !plain.contains("[[2:"),
                "{plain}"
            );
            assert!(!plain.contains("\\hl{"), "{hostile} -> {plain}");
            assert_eq!(strip(&plain), plain, "a second pass changes nothing");
        }
    }

    #[test]
    fn an_explanation_keeps_two_links_and_every_gender() {
        let text = "[[1:a]] [[2:b]] [[3:c]] [[1:d]] \\hl{3}{e} \\hl{2}{f} [[m:der G]] [[4:h]]";
        assert_eq!(
            explanation(text),
            "[[1:a]] [[2:b]] c [[1:d]] e \\hl{2}{f} [[m:der G]] h"
        );
        assert_eq!(explanation("$\\hl{1}{U}$ [[1:x"), "$\\hl{1}{U}$ [[1:x");
    }

    #[test]
    fn only_the_explanation_fields_keep_marks() {
        let mut reply = json!({
            "title": "[[1:T]]",
            "tasks": [{
                "prompt": "[[1:p]]", "hint": "\\hl{1}{h}",
                "answer": {"accept": ["[[m:der Tisch]]"], "say": "[[2:s]]",
                           "options": [{"key": "a", "text": "[[1:o]]"}]},
                "misconceptions": [{"repair": "[[1:r]]", "answers": ["[[1:w]]"]}],
                "sample_answer": "[[m:der M]]",
            }],
        });
        clean_fields(reply.as_object_mut().unwrap());
        assert_eq!(
            reply,
            json!({
                "title": "T",
                "tasks": [{
                    "prompt": "p", "hint": "h",
                    "answer": {"accept": ["der Tisch"], "say": "s",
                               "options": [{"key": "a", "text": "o"}]},
                    "misconceptions": [{"repair": "[[1:r]]", "answers": ["w"]}],
                    "sample_answer": "[[m:der M]]",
                }],
            })
        );
    }
}
