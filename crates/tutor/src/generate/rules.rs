//! The rules a repair names: the issue-code rows of docs/packs.md and the generation
//! rows of docs/generation.md, compiled in, and the checks the drafter adds on top of
//! `Pack::check` (prose without links or markup, the requested id, revision and schema,
//! sources only from the learner's excerpt, a reply cut at the token limit).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde_json::Value;

use super::prompt::PACKS_MD;
use super::{DraftProblem, DraftRequest};
use crate::practice::checks::task_rule;

/// docs/generation.md, compiled in (its "Generation codes" table).
const GENERATION_MD: &str = include_str!("../../../../docs/generation.md");

/// Codes the drafter adds to those of `Pack::check` (rows in docs/generation.md).
pub const GENERATION_CODES: [&str; 7] = [
    "reply_truncated",
    "not_schema_2",
    "pack_id_mismatch",
    "pack_rev_mismatch",
    "prose_url",
    "prose_markup",
    "source_not_from_request",
];

/// Rows `| `code` / `code` | meaning |` of the table under `heading`, up to the next
/// `## ` heading.
fn table_rows(doc: &'static str, heading: &str, out: &mut BTreeMap<&'static str, &'static str>) {
    let Some((_, rest)) = doc.split_once(heading) else {
        return;
    };
    let section = rest.split("\n## ").next().unwrap_or("");
    for line in section.lines() {
        let Some(row) = line.strip_prefix('|') else {
            continue;
        };
        let cells: Vec<&'static str> = row.split('|').map(str::trim).collect();
        // `| a | b |` splits into ["a", "b", ""].
        if cells.len() != 3 || !cells[2].is_empty() || cells[0].starts_with("---") {
            continue;
        }
        let mut codes = cells[0].split('`').skip(1).step_by(2).peekable();
        if codes.peek().is_none() {
            continue;
        }
        for code in codes {
            out.entry(code).or_insert(cells[1]);
        }
    }
}

fn rows() -> &'static BTreeMap<&'static str, &'static str> {
    static ROWS: OnceLock<BTreeMap<&'static str, &'static str>> = OnceLock::new();
    ROWS.get_or_init(|| {
        let mut m = BTreeMap::new();
        table_rows(PACKS_MD, "## Issue codes", &mut m);
        table_rows(GENERATION_MD, "## Generation codes", &mut m);
        m
    })
}

/// The docs row (meaning) of `code`, from docs/packs.md or docs/generation.md.
pub fn rule_for(code: &str) -> Option<&'static str> {
    rows().get(code).copied()
}

/// The rule of `code` for the repair text: the checks of model-written tasks have their own
/// words, every other code its docs row.
pub fn repair_rule(code: &str) -> Option<&'static str> {
    task_rule(code).or_else(|| rule_for(code))
}

/// Every code with a docs row.
pub fn documented_codes() -> Vec<&'static str> {
    rows().keys().copied().collect()
}

fn escape(key: &str) -> String {
    key.replace('~', "~0").replace('/', "~1")
}

fn at_token_start(text: &str, i: usize) -> bool {
    text[..i]
        .chars()
        .next_back()
        .is_none_or(|c| !c.is_alphanumeric())
}

/// Whether `s` holds a link: `scheme://`, `www.`, or a script, data, file or mail scheme
/// directly followed by something (so "the data: 3, 4" stays prose).
pub fn has_url(s: &str) -> bool {
    let lower = s.to_lowercase();
    if lower.contains("://") {
        return true;
    }
    for (i, _) in lower.match_indices("www.") {
        if at_token_start(&lower, i) && lower[i + 4..].starts_with(|c: char| c.is_alphanumeric()) {
            return true;
        }
    }
    // Script schemes are refused whatever follows (`javascript: alert(1)`, review 05b);
    // data, file and mail schemes only when text follows directly, so "the data: 3" stays.
    for scheme in ["javascript:", "vbscript:"] {
        if lower
            .match_indices(scheme)
            .any(|(i, _)| at_token_start(&lower, i))
        {
            return true;
        }
    }
    for scheme in ["data:", "file:", "mailto:"] {
        for (i, _) in lower.match_indices(scheme) {
            let next = lower[i + scheme.len()..].chars().next();
            if at_token_start(&lower, i) && next.is_some_and(|c| !c.is_whitespace()) {
                return true;
            }
        }
    }
    false
}

/// Whether `s` holds HTML: a tag (`<` then a letter, `/`, `!` or `?`, closed by `>`
/// before any other `<`) or a character reference (`&amp;`, `&#60;`, `&#x3c;`). Plain
/// comparisons such as "x < 3", "0<x<1" or "a < b > c" stay prose.
pub fn has_markup(s: &str) -> bool {
    let b = s.as_bytes();
    for (i, &c) in b.iter().enumerate() {
        if c == b'<' && is_tag(&b[i + 1..]) {
            return true;
        }
        if c == b'&' {
            let rest = &b[i + 1..];
            let end = rest.iter().take(12).position(|&x| x == b';');
            if let Some(end) = end
                && end > 0
            {
                let body = &rest[..end];
                let named =
                    body.iter().all(u8::is_ascii_alphanumeric) && body[0].is_ascii_alphabetic();
                let numeric = body[0] == b'#'
                    && body.len() > 1
                    && body[1..]
                        .iter()
                        .all(|x| x.is_ascii_hexdigit() || *x == b'x');
                if named || numeric {
                    return true;
                }
            }
        }
    }
    false
}

/// `rest` follows a `<`: a comment or declaration (`!`, `?`), a closing tag (`/name`),
/// or an opening tag whose name ends at `>`, `/` or a space followed by attributes with
/// `=`, closed by `>` before any other `<`.
fn is_tag(rest: &[u8]) -> bool {
    // One scan to the first `<` or `>`: it stops at the next `<`, so the scans of all
    // `<` of a string together stay linear (review 05b: a run of `<` was quadratic).
    let Some(close) = rest
        .iter()
        .position(|&x| x == b'<' || x == b'>')
        .filter(|&i| rest[i] == b'>')
    else {
        return false;
    };
    match rest.first() {
        Some(b'!' | b'?') => true,
        Some(b'/') => rest.get(1).is_some_and(u8::is_ascii_alphabetic),
        Some(f) if f.is_ascii_alphabetic() => {
            let name = rest
                .iter()
                .take_while(|x| x.is_ascii_alphanumeric())
                .count();
            // Review 05b: any ASCII whitespace may follow the name (`<b >`, `<img\tsrc=x>`,
            // `<a\nhref=x>`); "a < b and c > d" has no tag name directly after `<`, and
            // "a<b and c>d" has words but no attribute.
            let inside = &rest[name..close];
            match rest[name] {
                b'>' | b'/' => true,
                c if c.is_ascii_whitespace() => {
                    inside.iter().all(u8::is_ascii_whitespace) || inside.contains(&b'=')
                }
                _ => false,
            }
        }
        _ => false,
    }
}

/// Most prose problems recorded per draft; the rest are counted (review 05b: a reply
/// full of links must not amplify memory beyond its own size).
pub const MAX_PROSE_PROBLEMS: usize = 100;
/// Longest key kept in a reported path, in characters.
pub const MAX_PATH_SEGMENT_CHARS: usize = 64;
/// Longest reported path, in characters.
pub const MAX_PATH_CHARS: usize = 256;

/// A path segment: an array index or an object key (borrowed from the draft).
enum Seg<'a> {
    Index(usize),
    Key(&'a str),
}

/// Cuts `s` to `max` characters.
pub(crate) fn cut_chars(s: &str, max: usize) -> &str {
    match s.char_indices().nth(max) {
        Some((end, _)) => &s[..end],
        None => s,
    }
}

/// The JSON Pointer of `stack`, built only when a problem is recorded: keys cut to
/// [`MAX_PATH_SEGMENT_CHARS`], the whole path to [`MAX_PATH_CHARS`].
fn pointer(stack: &[Seg<'_>]) -> String {
    let mut path = String::new();
    for seg in stack {
        path.push('/');
        match seg {
            Seg::Index(i) => path.push_str(&i.to_string()),
            Seg::Key(k) => path.push_str(&escape(cut_chars(k, MAX_PATH_SEGMENT_CHARS))),
        }
        if path.chars().count() > MAX_PATH_CHARS {
            return cut_chars(&path, MAX_PATH_CHARS).to_string();
        }
    }
    path
}

/// Scans every string for links and markup. Records at most [`MAX_PROSE_PROBLEMS`] and
/// counts the rest in `omitted`; the depth is bounded by the core's limit (16), checked
/// before the draft was parsed.
fn walk<'a>(
    v: &'a Value,
    stack: &mut Vec<Seg<'a>>,
    out: &mut Vec<DraftProblem>,
    recorded: &mut usize,
    omitted: &mut usize,
) {
    match v {
        Value::String(s) => {
            let code = if has_url(s) {
                "prose_url"
            } else if has_markup(s) {
                "prose_markup"
            } else {
                return;
            };
            if *recorded < MAX_PROSE_PROBLEMS {
                *recorded += 1;
                out.push(DraftProblem {
                    code,
                    path: pointer(stack),
                });
            } else {
                *omitted += 1;
            }
        }
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                stack.push(Seg::Index(i));
                walk(item, stack, out, recorded, omitted);
                stack.pop();
            }
        }
        Value::Object(map) => {
            for (k, item) in map {
                stack.push(Seg::Key(k));
                walk(item, stack, out, recorded, omitted);
                stack.pop();
            }
        }
        _ => {}
    }
}

/// The drafter's own rules on a parsed draft (whether or not `Pack::check` accepted it).
/// Returns the problems and the number of prose problems not recorded.
pub(crate) fn generation_problems(v: &Value, req: &DraftRequest) -> (Vec<DraftProblem>, usize) {
    let mut out = Vec::new();
    let mut omitted = 0;
    let Some(obj) = v.as_object() else {
        return (out, omitted);
    };
    if obj.get("schema").and_then(Value::as_u64) == Some(1) {
        out.push(DraftProblem::new("not_schema_2", "/schema"));
    }
    if let Some(id) = obj.get("id").and_then(Value::as_str)
        && id != req.pack_id
    {
        out.push(DraftProblem::new("pack_id_mismatch", "/id"));
    }
    // Revision 0 is the core's `zero_revision`.
    if let Some(rev) = obj.get("rev").and_then(Value::as_u64)
        && rev > 1
    {
        out.push(DraftProblem::new("pack_rev_mismatch", "/rev"));
    }
    walk(v, &mut Vec::new(), &mut out, &mut 0, &mut omitted);
    // Sources: only the learner's excerpt, word for word.
    if let Some(Value::Array(sources)) = obj.get("sources") {
        match &req.source {
            None if !sources.is_empty() => {
                out.push(DraftProblem::new("source_not_from_request", "/sources"));
            }
            None => {}
            Some(src) => {
                // Review 05b: the title and location are the learner's too.
                let location = src.location_value();
                for (i, s) in sources.iter().enumerate() {
                    if s.get("title")
                        .and_then(Value::as_str)
                        .is_some_and(|t| t != src.title)
                    {
                        out.push(DraftProblem::new(
                            "source_not_from_request",
                            &format!("/sources/{i}/title"),
                        ));
                    }
                    let Some(excerpts) = s.get("excerpts").and_then(Value::as_array) else {
                        continue;
                    };
                    for (j, e) in excerpts.iter().enumerate() {
                        if e.get("location").is_some_and(|l| *l != location) {
                            out.push(DraftProblem::new(
                                "source_not_from_request",
                                &format!("/sources/{i}/excerpts/{j}/location"),
                            ));
                        }
                        if let Some(text) = e.get("text").and_then(Value::as_str)
                            && (text.trim().is_empty() || !src.text.contains(text))
                        {
                            out.push(DraftProblem::new(
                                "source_not_from_request",
                                &format!("/sources/{i}/excerpts/{j}/text"),
                            ));
                        }
                    }
                }
            }
        }
    }
    (out, omitted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_are_found_and_prose_stays() {
        for bad in [
            "see https://example.org",
            "visit www.example.com today",
            "javascript:alert(1)",
            "javascript: alert(1)",
            "see VBScript: x",
            "data:text/html,x",
            "ftp://host/file",
            "mail mailto:a@b.c",
        ] {
            assert!(has_url(bad), "{bad}");
        }
        for ok in [
            "the data: 3, 4 and 5",
            "a file: open it",
            "awww.",
            "x < 3 and y > 1",
            "ratio 3:1",
        ] {
            assert!(!has_url(ok), "{ok}");
        }
    }

    #[test]
    fn a_long_run_of_angle_brackets_is_scanned_in_linear_time() {
        // 500 000 `<` (the pack limit is 512 KiB): quadratic scanning would take minutes.
        for s in [
            "<".repeat(500_000),
            "<a".repeat(250_000),
            format!("{}>", "<".repeat(500_000)),
        ] {
            let t = std::hint::black_box(&s);
            assert!(!has_url(t));
            let _ = has_markup(t);
        }
        assert!(has_markup(&format!("{}<b>", "<".repeat(1000))));
    }

    fn req() -> DraftRequest {
        DraftRequest {
            pack_id: "p".into(),
            locale: "en".into(),
            topic: "t".into(),
            goal: String::new(),
            level: super::super::Level::Beginner,
            source: None,
        }
    }

    #[test]
    fn prose_problems_are_capped_and_paths_bounded() {
        // A long key over an array of many links: paths are built only for recorded
        // problems, keys are cut, and only MAX_PROSE_PROBLEMS are kept.
        let key = "k".repeat(200_000);
        let links: Vec<Value> = (0..20_000).map(|_| Value::from("www.a")).collect();
        let mut m = serde_json::Map::new();
        m.insert(key, Value::Array(links));
        let (problems, omitted) = generation_problems(&Value::Object(m), &req());
        assert_eq!(problems.len(), MAX_PROSE_PROBLEMS);
        assert_eq!(omitted, 20_000 - MAX_PROSE_PROBLEMS);
        for p in &problems {
            assert_eq!(p.code, "prose_url");
            assert!(p.path.chars().count() <= MAX_PATH_CHARS, "{}", p.path.len());
        }
        assert_eq!(
            problems[0].path,
            format!("/{}/0", "k".repeat(MAX_PATH_SEGMENT_CHARS))
        );
        // A deep path is cut as a whole.
        let deep = (0..10).fold(Value::from("<b>x</b>"), |v, i| {
            let mut m = serde_json::Map::new();
            m.insert(format!("{i}{}", "x".repeat(100)), v);
            Value::Object(m)
        });
        let (problems, _) = generation_problems(&deep, &req());
        assert_eq!(problems[0].code, "prose_markup");
        assert_eq!(problems[0].path.chars().count(), MAX_PATH_CHARS);
    }

    #[test]
    fn markup_is_found_and_comparisons_stay() {
        for bad in [
            "<b>bold</b>",
            "</div>",
            "<!-- x -->",
            "<br/>",
            "<a href=x>link</a>",
            "<img src=x onerror=alert(1)>",
            "<b >bold",
            "<script >alert(1)",
            "<img\tsrc=x>",
            "<a\nhref=x>link</a>",
            "fish &amp; chips",
            "&#60;script",
            "&#x3c;",
        ] {
            assert!(has_markup(bad), "{bad}");
        }
        for ok in [
            "If x < 3 then y > 1.",
            "0<x<1",
            "a<b and c>d is false",
            "a <b and c> d",
            "R & D",
            "x<y",
            "3 > 2 > 1",
        ] {
            assert!(!has_markup(ok), "{ok}");
        }
    }
}
