//! Full-text message search across non-archived conversations.
//!
//! Scans learner and tutor messages in Rust using the same matching rule as the UI's
//! `text-match.ts` (case-insensitive Unicode folding, Russian "ё" folded to "е", every
//! whitespace-separated query word present in the same message). No SQLite `LIKE` (which
//! does not fold Cyrillic), no schema migration, and no external dependency.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use crate::model::MAX_TITLE_CHARS;
use crate::{Store, StoreError};

/// Most search results returned across all threads.
pub const MAX_SEARCH_RESULTS: usize = 8;
/// Most search results returned from a single thread.
pub const MAX_RESULTS_PER_THREAD: usize = 3;
/// Longest search query accepted, in characters.
pub const MAX_SEARCH_QUERY_CHARS: usize = MAX_TITLE_CHARS;
/// Minimum trimmed query length that triggers a search.
const MIN_SEARCH_QUERY_CHARS: usize = 2;
/// Target maximum length of a one-line snippet, in characters.
const SNIPPET_CHARS: usize = 90;

/// One matching message returned to the command palette.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MessageHit {
    /// Thread holding the message.
    pub thread_id: String,
    /// Message identifier inside the thread.
    pub message_id: String,
    /// One-line plain-text excerpt around the first matched word.
    pub snippet: String,
}

impl Store {
    /// Searches visible plain text of learner and tutor messages in non-archived threads.
    ///
    /// Threads are ordered by last activity newest first (ignoring pinning); inside each
    /// thread the newest message comes first. Returns at most [`MAX_RESULTS_PER_THREAD`]
    /// hits per thread and [`MAX_SEARCH_RESULTS`] hits overall.
    pub fn message_search(&mut self, query: &str) -> Result<Vec<MessageHit>, StoreError> {
        if query.chars().count() > MAX_SEARCH_QUERY_CHARS {
            return Err(StoreError::Invalid {
                field: "query",
                reason: "is too long",
            });
        }
        if query
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
        {
            return Err(StoreError::Invalid {
                field: "query",
                reason: "must not contain control characters",
            });
        }
        let trimmed = query.trim();
        if trimmed.chars().count() < MIN_SEARCH_QUERY_CHARS {
            return Ok(Vec::new());
        }

        let mut folded_query = String::with_capacity(trimmed.len());
        fold_into(trimmed, &mut folded_query);
        let words: Vec<&str> = folded_query.split_whitespace().collect();
        if words.is_empty() {
            return Ok(Vec::new());
        }

        self.read(|c| {
            let thread_ids: Vec<String> = {
                let mut st = c.prepare(
                    "SELECT id FROM thread WHERE archived=0 ORDER BY updated_utc DESC, id ASC",
                )?;
                st.query_map([], |r| r.get(0))?
                    .collect::<rusqlite::Result<_>>()?
            };

            let mut msg_st = c.prepare(
                "SELECT id, kind, body FROM message
                 WHERE thread_id=?1 AND kind IN ('learner', 'tutor')
                 ORDER BY ordinal DESC",
            )?;

            let mut hits = Vec::with_capacity(MAX_SEARCH_RESULTS);
            let mut plain = String::with_capacity(1024);
            let mut folded = String::with_capacity(1024);

            for thread_id in &thread_ids {
                let mut in_thread = 0usize;
                let mut rows = msg_st.query([thread_id.as_str()])?;
                while let Some(row) = rows.next()? {
                    let body = row.get_ref(2)?.as_str().map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            2,
                            rusqlite::types::Type::Text,
                            Box::new(e),
                        )
                    })?;
                    if body.trim().is_empty() {
                        continue;
                    }
                    let kind = row.get_ref(1)?.as_str().map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            1,
                            rusqlite::types::Type::Text,
                            Box::new(e),
                        )
                    })?;

                    let is_learner = kind == "learner";
                    let needs_markdown = !is_learner;
                    folded.clear();
                    if needs_markdown {
                        plain.clear();
                        extract_tutor_plain(body, &mut plain);
                        if plain.is_empty() {
                            continue;
                        }
                        fold_into(&plain, &mut folded);
                    } else {
                        fold_into(body, &mut folded);
                    }
                    if !words.iter().all(|w| folded.contains(w)) {
                        continue;
                    }

                    if !needs_markdown {
                        plain.clear();
                        push_collapsed(body, &mut plain);
                        if plain.is_empty() {
                            continue;
                        }
                    }

                    let message_id: String = row.get(0)?;
                    let snippet = make_snippet(&plain, &words);
                    hits.push(MessageHit {
                        thread_id: thread_id.clone(),
                        message_id,
                        snippet,
                    });
                    in_thread += 1;
                    if hits.len() >= MAX_SEARCH_RESULTS {
                        return Ok(hits);
                    }
                    if in_thread >= MAX_RESULTS_PER_THREAD {
                        break;
                    }
                }
            }
            Ok(hits)
        })
    }
}

/// Lowercases `s` and folds Russian `ё` to `е`, appending into `out`.
fn fold_into(s: &str, out: &mut String) {
    out.reserve(s.len());
    for c in s.chars() {
        match c {
            'A'..='Z' => out.push((c as u8 + 32) as char),
            '\x00'..='\x7f' => out.push(c),
            'а'..='я' => out.push(c),
            'А'..='Я' => {
                if let Some(lc) = char::from_u32(c as u32 + 0x20) {
                    out.push(lc);
                }
            }
            'Ё' | 'ё' => out.push('е'),
            _ => {
                for lc in c.to_lowercase() {
                    out.push(if lc == 'ё' { 'е' } else { lc });
                }
            }
        }
    }
}

/// Appends `s` to `out` with every run of whitespace collapsed to a single space.
fn push_collapsed(s: &str, out: &mut String) {
    let mut need_space = !out.is_empty() && !out.ends_with(' ');
    for word in s.split_whitespace() {
        if need_space {
            out.push(' ');
        }
        out.push_str(word);
        need_space = true;
    }
}

/// Extracts from a tutor message what the learner reads, into `out`: the rules of the screen
/// (`ui/src/lib/ui/rich-text.ts`). `atlas-visual` blocks, colour marks, link targets and
/// Markdown punctuation are left out; code and HTML tags are text there and stay.
fn extract_tutor_plain(body: &str, out: &mut String) {
    let unmarked: Cow<'_, str> = if body.contains("[[") || body.contains("\\hl") {
        Cow::Owned(atlas_core::marks::strip(body))
    } else {
        Cow::Borrowed(body)
    };
    let mut fence: Option<(char, usize, bool)> = None;
    let mut line_buf = String::new();

    for raw_line in unmarked.lines() {
        if let Some((fc, flen, skip_block)) = fence {
            if is_fence_close(raw_line, fc, flen) {
                fence = None;
            } else if !skip_block {
                push_collapsed(raw_line, out);
            }
            continue;
        }
        if let Some((fc, flen, info)) = parse_fence_open(raw_line) {
            let skip = info
                .split_whitespace()
                .next()
                .is_some_and(|w| w.eq_ignore_ascii_case("atlas-visual"));
            fence = Some((fc, flen, skip));
            continue;
        }

        let trimmed = raw_line.trim();
        if trimmed.is_empty() || is_table_separator(trimmed) || is_thematic_break(trimmed) {
            continue;
        }

        let line = strip_block_prefixes(trimmed);
        if line.is_empty() || is_link_definition(line) {
            continue;
        }
        line_buf.clear();
        strip_inline_markdown(line, &mut line_buf);
        push_collapsed(&line_buf, out);
    }
}

fn parse_fence_open(line: &str) -> Option<(char, usize, &str)> {
    let rest = line.trim_start_matches([' ', '\t']);
    let c = rest.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let len = rest.bytes().take_while(|b| *b == c as u8).count();
    let info = rest[len..].trim();
    (len >= 3 && !(c == '`' && info.contains('`'))).then_some((c, len, info))
}

fn is_fence_close(line: &str, c: char, len: usize) -> bool {
    let t = line.trim();
    t.len() >= len && t.bytes().all(|b| b == c as u8)
}

fn is_table_separator(line: &str) -> bool {
    line.contains('|')
        && line.contains('-')
        && line
            .bytes()
            .all(|b| matches!(b, b'|' | b'-' | b':' | b' ' | b'\t'))
}

/// `[1]: https://…`: the screen shows nothing for it.
fn is_link_definition(line: &str) -> bool {
    line.starts_with('[')
        && line.find("]: ").is_some_and(|at| {
            let target = line[at + 3..].trim_start();
            target.starts_with("http://") || target.starts_with("https://")
        })
}

fn is_thematic_break(line: &str) -> bool {
    let mut marker = None;
    let mut count = 0usize;
    for b in line.bytes() {
        match b {
            b' ' | b'\t' => {}
            b'-' | b'*' | b'_' => {
                if let Some(m) = marker {
                    if m != b {
                        return false;
                    }
                } else {
                    marker = Some(b);
                }
                count += 1;
            }
            _ => return false,
        }
    }
    count >= 3
}

/// Removes leading Markdown blockquote (`>`), heading (`#`), and list (`-`, `*`, `+`, `1.`) markers.
fn strip_block_prefixes(mut s: &str) -> &str {
    loop {
        let before = s;
        s = s.trim_start();
        if let Some(rest) = s.strip_prefix('>') {
            s = rest.strip_prefix(' ').unwrap_or(rest);
            continue;
        }
        let hashes = s.bytes().take_while(|b| *b == b'#').count();
        if (1..=6).contains(&hashes) && s.as_bytes().get(hashes) == Some(&b' ') {
            s = &s[hashes + 1..];
            continue;
        }
        if let Some(first) = s.as_bytes().first()
            && matches!(first, b'-' | b'*' | b'+')
            && s.as_bytes().get(1) == Some(&b' ')
        {
            s = &s[2..];
            continue;
        }
        let digits = s.bytes().take_while(|b| b.is_ascii_digit()).count();
        if (1..=9).contains(&digits)
            && matches!(s.as_bytes().get(digits), Some(b'.' | b')'))
            && s.as_bytes().get(digits + 1) == Some(&b' ')
        {
            s = &s[digits + 2..];
            continue;
        }
        if s == before {
            return s;
        }
    }
}

/// Reads a line as the screen shows it: links by their label, no emphasis markers and table
/// pipes, code word for word. HTML tags stay, because the screen shows them as text.
fn strip_inline_markdown(s: &str, out: &mut String) {
    let bytes = s.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    // The next `](` at or after `i`, looked for once.
    let mut close = next_link_close(bytes, 0);
    while i < len {
        match bytes[i] {
            b'\\' if i + 1 < len && bytes[i + 1].is_ascii_punctuation() => {
                out.push(bytes[i + 1] as char);
                i += 2;
            }
            b'!' if bytes.get(i + 1) == Some(&b'[') => {
                if let Some((label, next)) = parse_md_link(s, i + 1, &mut close) {
                    strip_inline_markdown(label, out);
                    i = next;
                } else {
                    out.push('!');
                    i += 1;
                }
            }
            b'[' => {
                if let Some((label, next)) = parse_md_link(s, i, &mut close) {
                    strip_inline_markdown(label, out);
                    i = next;
                } else {
                    out.push('[');
                    i += 1;
                }
            }
            b'`' => {
                let run = bytes[i..].iter().take_while(|&&b| b == b'`').count();
                let from = i + run;
                if let Some(end) = code_end(bytes, from, run) {
                    out.push_str(&s[from..end]);
                    i = end + run;
                } else {
                    out.push_str(&s[i..from]);
                    i = from;
                }
            }
            b'&' => {
                let known = ENTITIES.iter().find(|(name, _)| s[i..].starts_with(name));
                let (name, shown) = known.unwrap_or(&("&", "&"));
                out.push_str(shown);
                i += name.len();
            }
            b'*' => {
                if bytes.get(i + 1) == Some(&b'*') {
                    i += 2;
                } else {
                    let prev_space = i == 0 || bytes[i - 1].is_ascii_whitespace();
                    let next_space = i + 1 >= len || bytes[i + 1].is_ascii_whitespace();
                    if prev_space && next_space {
                        out.push('*');
                    }
                    i += 1;
                }
            }
            b'~' if bytes.get(i + 1) == Some(&b'~') => {
                i += 2;
            }
            b'_' => {
                // Inside a word (`snake_case`) and as a blank between spaces it is text.
                let run = bytes[i..].iter().take_while(|&&b| b == b'_').count();
                let edge = |b: Option<&u8>| b.is_none_or(|b| b.is_ascii_whitespace());
                let inner =
                    |b: Option<&u8>| b.is_some_and(|b| b.is_ascii_alphanumeric() || *b >= 0x80);
                let before = i.checked_sub(1).and_then(|at| bytes.get(at));
                let after = bytes.get(i + run);
                if (inner(before) && inner(after)) || (edge(before) && edge(after)) {
                    out.push_str(&s[i..i + run]);
                }
                i += run;
            }
            b'|' => {
                out.push(' ');
                i += 1;
            }
            b'$' => {
                if bytes.get(i + 1) == Some(&b'$') {
                    i += 2;
                } else if let Some((tex, next)) = parse_inline_math(s, i) {
                    out.push_str(tex);
                    i = next;
                } else {
                    out.push('$');
                    i += 1;
                }
            }
            _ => {
                let ch = s[i..].chars().next().unwrap();
                out.push(ch);
                i += ch.len_utf8();
            }
        }
    }
}

/// The entities models write; the screen shows the character.
const ENTITIES: [(&str, &str); 6] = [
    ("&amp;", "&"),
    ("&lt;", "<"),
    ("&gt;", ">"),
    ("&quot;", "\""),
    ("&#39;", "'"),
    ("&nbsp;", " "),
];

/// Longest part of a line that is read ahead for the end of code or of a link's target, in bytes.
/// Without a limit a line of nothing but openings would be read again from every one.
const MAX_AHEAD: usize = 2048;

/// Where the code opened by `run` backticks before `from` ends: at a run of the same length.
fn code_end(bytes: &[u8], from: usize, run: usize) -> Option<usize> {
    let limit = bytes.len().min(from + MAX_AHEAD);
    let mut i = from;
    while i < limit {
        let here = bytes[i..]
            .iter()
            .take(MAX_AHEAD)
            .take_while(|&&b| b == b'`')
            .count();
        if here == run {
            return Some(i);
        }
        i += here.max(1);
    }
    None
}

fn next_link_close(bytes: &[u8], from: usize) -> Option<usize> {
    let at = bytes.get(from..)?.windows(2).position(|w| w == b"](")?;
    Some(from + at)
}

/// Parses `[label](target)` starting at `i` (which points at `[`). `close` is the next `](`.
fn parse_md_link<'a>(s: &'a str, i: usize, close: &mut Option<usize>) -> Option<(&'a str, usize)> {
    if close.is_some_and(|at| at <= i) {
        *close = next_link_close(s.as_bytes(), i + 1);
    }
    let rest = &s[i + 1..];
    let close_bracket = (*close)? - (i + 1);
    let label = &rest[..close_bracket];
    let after_open = &rest[close_bracket + 2..];
    let mut depth = 1usize;
    for (at, b) in after_open.bytes().take(MAX_AHEAD).enumerate() {
        match b {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some((label, i + 1 + close_bracket + 2 + at + 1));
                }
            }
            _ => {}
        }
    }
    None
}

/// Parses paired inline `$tex$` (skipping money like `$5 and $10`).
fn parse_inline_math(s: &str, i: usize) -> Option<(&str, usize)> {
    let body = &s[i + 1..];
    if body.is_empty() || body.starts_with(char::is_whitespace) {
        return None;
    }
    let mut escaped = false;
    for (at, c) in body.char_indices() {
        if at > 512 {
            return None;
        }
        if !escaped && c == '$' {
            let tex = &body[..at];
            if tex.trim().is_empty()
                || tex.ends_with(char::is_whitespace)
                || body[at + 1..].starts_with(|n: char| n.is_ascii_digit())
            {
                return None;
            }
            return Some((tex, i + 1 + at + 1));
        }
        escaped = !escaped && c == '\\';
    }
    None
}

fn is_combining_or_joiner(c: char) -> bool {
    matches!(
        c,
        '\u{0300}'..='\u{036F}'
            | '\u{1AB0}'..='\u{1AFF}'
            | '\u{1DC0}'..='\u{1DFF}'
            | '\u{20D0}'..='\u{20FF}'
            | '\u{FE20}'..='\u{FE2F}'
            | '\u{200D}'
            | '\u{FE0E}'..='\u{FE0F}'
    )
}

/// Builds a one-line snippet of at most ~[`SNIPPET_CHARS`] characters around the first
/// matched word, cut at word borders with `…` where text was trimmed.
///
/// Maps folded byte offsets back to original UTF-8 char boundaries via an explicit table,
/// so characters whose lowercase form changes length (such as `İ`) never drift or panic.
fn make_snippet(plain: &str, words: &[&str]) -> String {
    let chars: Vec<(usize, char)> = plain.char_indices().collect();
    let total = chars.len();
    if total <= SNIPPET_CHARS {
        return plain.to_owned();
    }

    let mut folded = String::with_capacity(plain.len());
    let mut orig_char_idx: Vec<usize> = Vec::with_capacity(plain.len() + 1);
    for (ci, &(_, c)) in chars.iter().enumerate() {
        for lc in c.to_lowercase() {
            let mapped = if lc == 'ё' { 'е' } else { lc };
            let mut buf = [0u8; 4];
            let enc = mapped.encode_utf8(&mut buf);
            for _ in 0..enc.len() {
                orig_char_idx.push(ci);
            }
            folded.push_str(enc);
        }
    }
    orig_char_idx.push(total);

    let first_folded = words
        .iter()
        .filter_map(|w| folded.find(w))
        .min()
        .unwrap_or(0);
    let match_ci = orig_char_idx[first_folded].min(total.saturating_sub(1));

    let lead = SNIPPET_CHARS / 3;
    let mut start = match_ci.saturating_sub(lead);
    let mut end = (start + SNIPPET_CHARS).min(total);
    if end == total {
        start = total.saturating_sub(SNIPPET_CHARS);
    }

    // Snap `start` forward to a word boundary without moving past `match_ci`.
    if start > 0 {
        if !chars[start - 1].1.is_whitespace() && !chars[start].1.is_whitespace() {
            let mut next = start;
            while next < match_ci && !chars[next].1.is_whitespace() {
                next += 1;
            }
            while next < match_ci && chars[next].1.is_whitespace() {
                next += 1;
            }
            if next < match_ci {
                start = next;
            }
        }
        while start < match_ci && chars[start].1.is_whitespace() {
            start += 1;
        }
        while start > 0 && is_combining_or_joiner(chars[start].1) {
            start -= 1;
        }
    }

    // Snap `end` backward to a word boundary while keeping the matched word inside.
    if end < total {
        if !chars[end].1.is_whitespace() && !chars[end - 1].1.is_whitespace() {
            let mut prev = end;
            while prev > match_ci && !chars[prev - 1].1.is_whitespace() {
                prev -= 1;
            }
            while prev > match_ci && chars[prev - 1].1.is_whitespace() {
                prev -= 1;
            }
            if prev > start + 10 && prev > match_ci {
                end = prev;
            }
        }
        while end > start + 1 && chars[end - 1].1.is_whitespace() {
            end -= 1;
        }
        while end > start + 1 && end < total && is_combining_or_joiner(chars[end].1) {
            end -= 1;
        }
    }

    let start_byte = chars[start].0;
    let end_byte = if end < total {
        chars[end].0
    } else {
        plain.len()
    };

    let mut out = String::with_capacity(end_byte - start_byte + 6);
    if start > 0 {
        out.push('…');
    }
    out.push_str(&plain[start_byte..end_byte]);
    if end < total {
        out.push('…');
    }
    out
}

#[cfg(test)]
mod tests {
    use atlas_core::model::UtcMillis;
    use serde_json::json;

    use super::*;
    use crate::model::{MessageKind, MessageStatus, NewMessage, NewThread, ThreadKind};

    fn thread(s: &mut Store, id: &str, title: &str, at: i64) {
        s.thread_create(
            &NewThread {
                id: id.to_owned(),
                subject: "math".to_owned(),
                title: title.to_owned(),
                kind: ThreadKind::Own,
                topic: None,
            },
            UtcMillis(at),
        )
        .unwrap();
    }

    fn say(
        s: &mut Store,
        thread_id: &str,
        id: &str,
        kind: MessageKind,
        body: &str,
        attachment: Option<serde_json::Value>,
        at: i64,
    ) {
        s.message_append(
            &NewMessage {
                id: id.to_owned(),
                thread_id: thread_id.to_owned(),
                kind,
                body: body.to_owned(),
                attachment,
                status: MessageStatus::Complete,
            },
            UtcMillis(at),
        )
        .unwrap();
    }

    #[test]
    fn cyrillic_case_and_yo_folding() {
        let mut s = Store::open_in_memory(UtcMillis(1)).unwrap();
        thread(&mut s, "t-1", "Physics", 100);
        say(
            &mut s,
            "t-1",
            "m-1",
            MessageKind::Tutor,
            "Чёткий расчёт ускорения на плоскости.",
            None,
            101,
        );

        let hits = s.message_search("ЧЕТКИЙ расчет").unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].thread_id, "t-1");
        assert_eq!(hits[0].message_id, "m-1");
        assert!(hits[0].snippet.contains("Чёткий расчёт"));

        // Searching with ё also matches е.
        let hits2 = s.message_search("ускорёния").unwrap();
        assert_eq!(hits2.len(), 1);
        let hits3 = s.message_search("чёткий").unwrap();
        assert_eq!(hits3.len(), 1);
    }

    #[test]
    fn multi_word_must_be_in_same_message() {
        let mut s = Store::open_in_memory(UtcMillis(1)).unwrap();
        thread(&mut s, "t-1", "Topic", 100);
        say(
            &mut s,
            "t-1",
            "m-1",
            MessageKind::Learner,
            "alpha beta",
            None,
            101,
        );
        say(
            &mut s,
            "t-1",
            "m-2",
            MessageKind::Tutor,
            "gamma delta",
            None,
            102,
        );

        assert!(s.message_search("alpha gamma").unwrap().is_empty());
        let hits = s.message_search("delta gamma").unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].message_id, "m-2");
    }

    #[test]
    fn archived_threads_and_system_messages_are_excluded() {
        let mut s = Store::open_in_memory(UtcMillis(1)).unwrap();
        thread(&mut s, "t-active", "Active", 100);
        thread(&mut s, "t-arch", "Archived", 200);
        say(
            &mut s,
            "t-active",
            "m-sys",
            MessageKind::System,
            "quantum receipt",
            None,
            101,
        );
        say(
            &mut s,
            "t-arch",
            "m-arch",
            MessageKind::Tutor,
            "quantum explanation",
            None,
            201,
        );
        s.thread_archive("t-arch", true, UtcMillis(202)).unwrap();

        assert!(s.message_search("quantum").unwrap().is_empty());
    }

    #[test]
    fn ordering_and_limits_ignore_pinning() {
        let mut s = Store::open_in_memory(UtcMillis(1)).unwrap();
        // t-old is pinned, but t-new has newer activity.
        thread(&mut s, "t-old", "Old pinned", 100);
        thread(&mut s, "t-mid", "Mid", 200);
        thread(&mut s, "t-new", "New", 300);
        s.thread_pin("t-old", true, UtcMillis(105)).unwrap();

        // 4 matching messages in each thread (12 total).
        for (tid, base) in [("t-old", 110), ("t-mid", 210), ("t-new", 310)] {
            for k in 1..=4 {
                say(
                    &mut s,
                    tid,
                    &format!("{tid}-m-{k}"),
                    MessageKind::Tutor,
                    &format!("vector space example {k}"),
                    None,
                    base + k,
                );
            }
        }

        let hits = s.message_search("vector").unwrap();
        // Limit 8 total, at most 3 per thread, newest thread first, newest message first.
        let ids: Vec<&str> = hits.iter().map(|h| h.message_id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "t-new-m-4",
                "t-new-m-3",
                "t-new-m-2",
                "t-mid-m-4",
                "t-mid-m-3",
                "t-mid-m-2",
                "t-old-m-4",
                "t-old-m-3",
            ]
        );
    }

    #[test]
    fn ignores_drawing_source_markdown_html_and_attachments() {
        let mut s = Store::open_in_memory(UtcMillis(1)).unwrap();
        thread(&mut s, "t-1", "Visuals", 100);
        say(
            &mut s,
            "t-1",
            "m-1",
            MessageKind::Tutor,
            "## Slope\n\nThe [[1:steepness]] is **clear** in [the guide](https://secret.example/hidden).\n\n```atlas-visual\n{\"kind\":\"svg\",\"title\":\"Draw\",\"svg\":\"<svg><path id=\\\"secret_svg_token\\\"/></svg>\"}\n```",
            Some(json!({
                "model_label": "SecretModel",
                "code": "secret_error_code",
                "visuals": [{
                    "at": 10,
                    "block": {
                        "kind": "function_plot",
                        "title": "SecretPlotTitle",
                        "expr": "secret_expr_token"
                    }
                }]
            })),
            101,
        );
        say(
            &mut s,
            "t-1",
            "m-2",
            MessageKind::Learner,
            "My question about slope",
            Some(json!({
                "composer": {
                    "kind": "excerpt",
                    "text": "secret_attachment_text"
                }
            })),
            102,
        );

        for hidden in [
            "secret_svg_token",
            "secret.example",
            "secret_expr_token",
            "SecretPlotTitle",
            "secret_error_code",
            "SecretModel",
            "secret_attachment_text",
            "atlas-visual",
        ] {
            assert!(
                s.message_search(hidden).unwrap().is_empty(),
                "must not match {hidden}"
            );
        }

        let hits = s.message_search("steepness guide").unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].message_id, "m-1");
        assert!(!hits[0].snippet.contains("[[1:"));
        assert!(!hits[0].snippet.contains("**"));
        assert!(!hits[0].snippet.contains("https://"));
        assert!(hits[0].snippet.contains("steepness"));
    }

    #[test]
    fn snippet_cutting_with_emoji_combining_marks_and_dotted_i() {
        let mut s = Store::open_in_memory(UtcMillis(1)).unwrap();
        thread(&mut s, "t-1", "Unicode", 100);
        // Many Turkish 'İ' characters before the match shift byte length on lowercasing
        // ('İ' is 2 bytes UTF-8, lowercase 'i\u{307}' is 3 bytes UTF-8).
        let prefix = "İstanbul ".repeat(12);
        let middle = "👨‍👩‍👧‍👦 café\u{0301} targetword ";
        let suffix = "завершение предложения с длинным хвостом ".repeat(4);
        let body = format!("{prefix}{middle}{suffix}");
        say(&mut s, "t-1", "m-1", MessageKind::Tutor, &body, None, 101);

        let hits = s.message_search("targetword").unwrap();
        assert_eq!(hits.len(), 1);
        let sn = &hits[0].snippet;
        assert!(sn.contains("targetword"), "snippet: {sn}");
        assert!(sn.starts_with('…'), "snippet: {sn}");
        assert!(sn.ends_with('…'), "snippet: {sn}");
        assert!(
            sn.chars().count() <= 96,
            "snippet too long: {}",
            sn.chars().count()
        );
    }

    #[test]
    fn short_query_returns_empty_and_too_long_is_refused() {
        let mut s = Store::open_in_memory(UtcMillis(1)).unwrap();
        thread(&mut s, "t-1", "T", 100);
        say(
            &mut s,
            "t-1",
            "m-1",
            MessageKind::Learner,
            "ab cd",
            None,
            101,
        );

        assert!(s.message_search("").unwrap().is_empty());
        assert!(s.message_search("   ").unwrap().is_empty());
        assert!(s.message_search("a").unwrap().is_empty());
        assert!(s.message_search(" a ").unwrap().is_empty());
        assert_eq!(s.message_search("ab").unwrap().len(), 1);

        let long = "a".repeat(MAX_SEARCH_QUERY_CHARS + 1);
        assert!(matches!(
            s.message_search(&long),
            Err(StoreError::Invalid { field: "query", .. })
        ));
    }

    #[test]
    fn a_reply_is_searched_as_the_screen_shows_it() {
        let read = |body: &str| {
            let mut out = String::new();
            extract_tutor_plain(body, &mut out);
            out
        };
        for (body, shown) in [
            (
                "Put the <script> tag last. Photosynthesis",
                "Put the <script> tag last. Photosynthesis",
            ),
            ("`<script>` then `Vec<String>`", "<script> then Vec<String>"),
            (
                "```html\n<style>.box { color: crimson }</style>\n```",
                "<style>.box { color: crimson }</style>",
            ),
            ("`__init__` and ``a*b ` c``", "__init__ and a*b ` c"),
            (
                "_important_ snake_case and ____ here",
                "important snake_case and ____ here",
            ),
            ("- alpha\n- beta\n\n---\n\n1. gamma", "alpha beta gamma"),
            ("R&amp;D &lt;b&gt; AT&T", "R&D <b> AT&T"),
            ("see [it][1]\n\n[1]: https://secret.example", "see [it][1]"),
            ("one `open and [half](link", "one `open and [half](link"),
            ("![alt](https://a.example/x_(y)) **end**", "alt end"),
        ] {
            assert_eq!(read(body), shown, "{body}");
        }
    }

    #[test]
    fn a_line_of_brackets_is_read_in_linear_time() {
        let started = std::time::Instant::now();
        for hostile in [
            "[".repeat(400_000),
            "[a](".repeat(100_000),
            "` `` ".repeat(80_000),
        ] {
            let mut out = String::new();
            strip_inline_markdown(&hostile, &mut out);
            assert!(!out.is_empty());
        }
        assert!(started.elapsed().as_secs() < 20, "{:?}", started.elapsed());
    }

    /// Performance measurement on ~20 MB of messages (run with `--release -- --ignored --nocapture`).
    #[test]
    #[ignore]
    fn bench_message_search_20mb() {
        use std::time::Instant;

        let dir = std::env::temp_dir().join(format!("atlas-search-bench-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Store::open(&dir, UtcMillis(1)).unwrap();
        let threads = 40;
        let msgs_per_thread = 500;
        // ~1 KB per message * 20,000 messages ≈ 20 MB.
        let chunk = "Кинетическая энергия и импульс тела в инерциальной системе отсчёта зависят от массы и скорости. ";
        let body = chunk.repeat(6); // ~1050 bytes
        // A reply as models write it: headings, bold, lists, formulas, a link and some code.
        let reply = format!(
            "## Энергия\n\n{chunk}**Важно:** $E = mv^2/2$, см. [таблицу](https://example.org/a).\n\n- {chunk}\n- `v = 3` и *импульс*\n\n```python\nprint(m * v)\n```\n\n{chunk}{chunk}"
        );
        let mut t_ms = 1_000_000i64;
        for ti in 0..threads {
            let tid = format!("t-{ti:03}");
            thread(&mut s, &tid, &format!("Topic {ti}"), t_ms);
            for mi in 0..msgs_per_thread {
                t_ms += 1;
                let text = if ti == 0 && mi == 0 {
                    format!("{body} уникальноесловопоиска")
                } else if mi % 2 == 0 {
                    body.clone()
                } else {
                    reply.clone()
                };
                say(
                    &mut s,
                    &tid,
                    &format!("m-{ti:03}-{mi:04}"),
                    if mi % 2 == 0 {
                        MessageKind::Learner
                    } else {
                        MessageKind::Tutor
                    },
                    &text,
                    None,
                    t_ms,
                );
            }
        }

        // First run (cold worst-case: match is in the oldest message of the oldest thread).
        let t0 = Instant::now();
        let res = s.message_search("уникальноесловопоиска").unwrap();
        let first_ms = t0.elapsed().as_secs_f64() * 1000.0;
        assert_eq!(res.len(), 1);

        // Warm runs: median of 9 runs.
        let mut times = Vec::with_capacity(9);
        for _ in 0..9 {
            let start = Instant::now();
            let res = s.message_search("уникальноесловопоиска").unwrap();
            times.push(start.elapsed().as_secs_f64() * 1000.0);
            assert_eq!(res.len(), 1);
        }
        times.sort_by(|a, b| a.total_cmp(b));
        let median_ms = times[times.len() / 2];
        println!(
            "bench_message_search_20mb: first={first_ms:.2} ms, warm_median={median_ms:.2} ms (min={:.2} ms, max={:.2} ms)",
            times[0],
            times[times.len() - 1]
        );
        drop(s);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
