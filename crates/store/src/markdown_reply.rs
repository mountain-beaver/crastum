//! A tutor reply (or a note, which may hold one) as Markdown for another program.
//!
//! The text is model output. Inside Crastum the page cleans it; another viewer may not, so
//! here nothing outside code can become HTML, load a picture or point a link at anything but
//! the web and mail. Viewers disagree about where code and formulas begin, so the text is not
//! only escaped but written so that they cannot disagree: a fence always stands at the start
//! of a line and is closed, a backtick or a dollar sign without a partner is escaped, and a
//! formula holds no backtick.

use serde_json::Value;

/// Longest formula looked for, in bytes: an opener without an end must not scan the whole text.
const MAX_TEX: usize = 4000;
/// Most drawings named, as many as a reply can hold.
const MAX_DRAWINGS: usize = 4;

/// The reply with a line `[Drawing: title]` where a drawing stood, and without colour marks.
pub(crate) fn reply(body: &str, attachment: Option<&Value>) -> String {
    let text = with_drawings(body, attachment);
    markdown(&atlas_core::marks::strip(&text))
}

/// Puts the titles of the stored drawings at their places (UTF-16 offsets into the reply).
fn with_drawings(body: &str, attachment: Option<&Value>) -> String {
    let mut places: Vec<(usize, String)> = attachment
        .and_then(|a| a.get("visuals"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|v| {
            let at = usize::try_from(v.get("at")?.as_u64()?).ok()?;
            let title = v.get("block")?.get("title")?.as_str()?;
            // A title is one line of words: it must not open code or a formula in the reply.
            let title: String = title
                .chars()
                .filter(|c| !matches!(c, '`' | '$' | '[' | ']' | '\\'))
                .map(|c| if c.is_whitespace() { ' ' } else { c })
                .collect();
            Some((at, title))
        })
        .take(MAX_DRAWINGS)
        .collect();
    if places.is_empty() {
        return body.to_owned();
    }
    places.sort_by_key(|(at, _)| *at);
    let mut out = String::with_capacity(body.len() + 64);
    let mut places = places.into_iter().peekable();
    let mut units = 0;
    for c in body.chars() {
        while let Some((_, title)) = places.next_if(|(at, _)| *at <= units) {
            out.push_str(&format!("\n\n[Drawing: {title}]\n\n"));
        }
        out.push(c);
        units += c.len_utf16();
    }
    for (_, title) in places {
        out.push_str(&format!("\n\n[Drawing: {title}]\n\n"));
    }
    out
}

/// A line that opens a fence: its indent, the fence character, its length and the language.
fn fence_open(line: &str) -> Option<(usize, char, usize, &str)> {
    let rest = line.trim_start_matches([' ', '\t']);
    let c = rest.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let len = rest.chars().take_while(|x| *x == c).count();
    let info = rest[len..].trim();
    (len >= 3 && !(c == '`' && info.contains('`'))).then_some((
        line.len() - rest.len(),
        c,
        len,
        info,
    ))
}

fn fence_close(line: &str, c: char, len: usize) -> bool {
    let line = line.trim();
    line.chars().count() >= len && line.chars().all(|x| x == c)
}

/// `line` without up to `indent` leading blanks.
fn dedent(line: &str, indent: usize) -> &str {
    let blanks = line
        .bytes()
        .take(indent)
        .take_while(|b| matches!(b, b' ' | b'\t'))
        .count();
    &line[blanks..]
}

/// Untrusted Markdown as Markdown that is safe to open anywhere.
fn markdown(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::with_capacity(text.len() + 64);
    let mut prose = String::new();
    let mut lines = text.split('\n');
    while let Some(line) = lines.next() {
        let Some((indent, c, len, info)) = fence_open(line) else {
            prose.push_str(line);
            prose.push('\n');
            continue;
        };
        flush(&mut prose, &mut out);
        let mut body = String::new();
        for line in lines.by_ref() {
            if fence_close(line, c, len) {
                break;
            }
            body.push_str(dedent(line, indent));
            body.push('\n');
        }
        let longest = body
            .split(|x| x != '`')
            .map(str::len)
            .max()
            .unwrap_or_default();
        let fence = "`".repeat((longest + 1).max(3));
        let language: String = info
            .chars()
            .take_while(|x| x.is_alphanumeric() || matches!(x, '+' | '#' | '-' | '_' | '.'))
            .take(20)
            .collect();
        if !out.is_empty() && !out.ends_with("\n\n") {
            out.push('\n');
        }
        out.push_str(&format!("{fence}{language}\n{body}{fence}\n\n"));
    }
    flush(&mut prose, &mut out);
    let end = out.trim_end().len();
    out.truncate(end);
    out.push('\n');
    out
}

fn flush(prose: &mut String, out: &mut String) {
    // A paragraph ends every span: nothing left open reaches into the next one.
    let mut rest = prose.as_str();
    while let Some(at) = rest.find("\n\n") {
        paragraph(&rest[..at], out);
        out.push_str("\n\n");
        rest = rest[at + 2..].trim_start_matches('\n');
    }
    paragraph(rest, out);
    prose.clear();
}

/// The formula at the start of `s`: its length with the delimiters, its TeX, whether it
/// stands on its own line.
fn formula(s: &str) -> Option<(usize, &str, bool)> {
    let (open, close, display) = if s.starts_with("$$") {
        ("$$", "$$", true)
    } else if s.starts_with('$') {
        ("$", "$", false)
    } else if s.starts_with("\\(") {
        ("\\(", "\\)", false)
    } else if s.starts_with("\\[") {
        ("\\[", "\\]", true)
    } else {
        return None;
    };
    let body = &s[open.len()..];
    let mut skip = false;
    for (at, c) in body.char_indices() {
        if at > MAX_TEX {
            return None;
        }
        if !skip && body[at..].starts_with(close) {
            let tex = &body[..at];
            let dollar = open == "$";
            // `$5 and $10` is money, as on the page: no blank inside the signs, no digit after.
            if tex.trim().is_empty()
                || dollar
                    && (tex.starts_with(char::is_whitespace)
                        || tex.ends_with(char::is_whitespace)
                        || body[at + 1..].starts_with(|c: char| c.is_ascii_digit()))
            {
                return None;
            }
            return Some((open.len() + at + close.len(), tex.trim(), display));
        }
        skip = !skip && c == '\\';
    }
    None
}

/// The code span at the start of `s` within its line: its length and its content.
fn code_span(s: &str) -> Option<(usize, &str)> {
    let line = s.split('\n').next().unwrap_or_default();
    let ticks = |s: &str| s.bytes().take_while(|b| *b == b'`').count();
    let len = ticks(line);
    let mut at = len;
    while let Some(next) = line[at..].find('`') {
        let run = ticks(&line[at + next..]);
        if run == len {
            return Some((at + next + run, &line[len..at + next]));
        }
        at += next + run;
    }
    None
}

/// Whether a link may point there: the web, mail, or a place in the same text.
fn known_target(s: &str) -> bool {
    let s = s.trim_start();
    ["http://", "https://", "mailto:", "#"]
        .iter()
        .any(|scheme| {
            s.get(..scheme.len())
                .is_some_and(|x| x.eq_ignore_ascii_case(scheme))
        })
}

/// One character of prose, or two that belong together; returns how many bytes it read.
fn plain(s: &str, out: &mut String) -> usize {
    if s.starts_with('<') {
        out.push_str("&lt;");
        return 1;
    }
    // The words of a code span may follow a `!` of the text before it.
    if s.starts_with('[') && out.ends_with('!') {
        out.push_str("\\[");
        return 1;
    }
    for (from, to) in [("![", "!\\["), ("]:", "]\\:")] {
        if s.starts_with(from) {
            out.push_str(to);
            return from.len();
        }
    }
    if let Some(target) = s.strip_prefix("](") {
        out.push_str(if known_target(target) { "](" } else { "]\\(" });
        return 2;
    }
    let mut chars = s.chars();
    let Some(c) = chars.next() else { return 0 };
    if matches!(c, '$' | '`') {
        out.push('\\');
    }
    out.push(c);
    let mut read = c.len_utf8();
    // An escaped sign stays escaped; `\<` must not hide the `<` from the rule above.
    if c == '\\'
        && let Some(next) = chars.next()
        && next.is_ascii_punctuation()
        && next != '<'
    {
        out.push(next);
        read += 1;
    }
    read
}

fn paragraph(text: &str, out: &mut String) {
    let mut at = 0;
    // Failed searches of one paragraph: a text full of openers is still read in linear time.
    let mut lonely = 0usize;
    while at < text.len() {
        let s = &text[at..];
        if s.starts_with('`') {
            let run = s.bytes().take_while(|b| *b == b'`').count();
            match (lonely < 64).then(|| code_span(s)).flatten() {
                Some((read, code)) => {
                    span(code, run, out);
                    at += read;
                }
                None => {
                    lonely += 1;
                    out.push_str(&"\\`".repeat(run));
                    at += run;
                }
            }
            continue;
        }
        if s.starts_with('$') || s.starts_with("\\(") || s.starts_with("\\[") {
            if lonely < 64
                && let Some((read, tex, display)) = formula(s)
            {
                let tex = tex
                    .replace('`', "'")
                    .replace('<', "\\lt ")
                    .replace("![", "! [")
                    .replace("](", "] (")
                    .replace("]:", "] :");
                let sign = if display { "$$" } else { "$" };
                // A dollar sign inside other delimiters would end the formula early.
                let tex = if tex.contains('$') {
                    tex.replace('$', "")
                } else {
                    tex
                };
                out.push_str(&format!("{sign}{tex}{sign}"));
                at += read;
                continue;
            }
            lonely += 1;
            if s.starts_with("$$") {
                out.push_str("\\$\\$");
                at += 2;
                continue;
            }
        }
        at += plain(s, out);
    }
}

/// The end of `out` back to the last character `stop` accepts; `None` when that is very far.
fn tail(out: &str, stop: impl Fn(char) -> bool) -> Option<&str> {
    const FAR: usize = 2048;
    for (at, c) in out.char_indices().rev() {
        if stop(c) {
            return Some(&out[at + c.len_utf8()..]);
        }
        if out.len() - at > FAR {
            return None;
        }
    }
    Some(out)
}

/// Whether a viewer may read the text before a code span on into it: a bare web address
/// reaches to the next blank, the words of a link to their bracket.
fn reaches_in(out: &str, code: &str) -> bool {
    let address = tail(out, char::is_whitespace).is_none_or(|word| {
        let word = word.to_ascii_lowercase();
        word.contains("://") || word.contains("www.")
    });
    let bracket = code.contains("]:") || code.contains("](");
    address || bracket && tail(out, |c| c == '\n').is_none_or(|l| l.contains('['))
}

/// A code span. One that holds markup and stands where a viewer may read something else
/// before the code (a table cell, a formula, a web address) is written as plain words.
fn span(code: &str, run: usize, out: &mut String) {
    let markup = ["<", "![", "](", "]:"].iter().any(|x| code.contains(x));
    let breaks = ["|", "$", "\\)", "\\]"].iter().any(|x| code.contains(x));
    if markup && (breaks || reaches_in(out, code)) {
        let mut at = 0;
        while at < code.len() {
            // The steps of `plain` always end between characters.
            at += plain(&code[at..], out);
        }
        return;
    }
    let ticks = "`".repeat(run);
    out.push_str(&ticks);
    out.push_str(code);
    out.push_str(&ticks);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn md(text: &str) -> String {
        reply(text, None)
    }

    #[test]
    fn an_answer_stays_markdown_without_colour_marks() {
        for (body, file) in [
            ("", "\n"),
            (
                "## Slope\n\n- *one*\n- **two**",
                "## Slope\n\n- *one*\n- **two**\n",
            ),
            ("the [[1:slope]] $\\hl{1}{k}x$", "the slope $kx$\n"),
            ("[[m:der Tisch]]", "der Tisch\n"),
            // Other programs know only dollar signs.
            (
                "\\(a+b\\) and \\[ \\frac{1}{2} \\]",
                "$a+b$ and $$\\frac{1}{2}$$\n",
            ),
            (
                "$$\n\\begin{aligned} a &= b \\\\ c &= d \\end{aligned}\n$$",
                "$$\\begin{aligned} a &= b \\\\ c &= d \\end{aligned}$$\n",
            ),
            ("costs $5 and $10", "costs \\$5 and \\$10\n"),
            (
                "| a | b |\n|---|---|\n| 1 | 2 |",
                "| a | b |\n|---|---|\n| 1 | 2 |\n",
            ),
            ("see [this](https://a.b/c)", "see [this](https://a.b/c)\n"),
            ("one\r\ntwo\n\n\n\nthree", "one\ntwo\n\nthree\n"),
            ("use `a < b` here", "use `a < b` here\n"),
        ] {
            assert_eq!(md(body), file, "{body}");
        }
    }

    #[test]
    fn code_keeps_its_characters_and_every_fence_is_closed() {
        assert_eq!(
            md("Run:\n```rust\nlet a: Vec<u8> = vec![1];\n```\nDone"),
            "Run:\n\n```rust\nlet a: Vec<u8> = vec![1];\n```\n\nDone\n"
        );
        // In a list the fence moves to the start of the line.
        assert_eq!(
            md("1. Do\n   ```py\n   if a:\n     b\n   ```\n2. Next"),
            "1. Do\n\n```py\nif a:\n  b\n```\n\n2. Next\n"
        );
        assert_eq!(md("~~~\n```\n<b>\n"), "````\n```\n<b>\n\n````\n");
        assert_eq!(md("```\nopen"), "```\nopen\n```\n");
        assert_eq!(md("```js onload=<x>\n1\n```"), "```js\n1\n```\n");
    }

    #[test]
    fn nothing_outside_code_loads_or_runs() {
        for (body, file) in [
            (
                "<img src=x onerror=alert(1)>",
                "&lt;img src=x onerror=alert(1)>\n",
            ),
            ("\\<b>", "\\&lt;b>\n"),
            ("![x](http://e/p.png)", "!\\[x](http://e/p.png)\n"),
            ("![[file]]", "!\\[[file]]\n"),
            (
                "![x][r]\n\n[r]: http://e/p.png",
                "!\\[x][r]\n\n[r]\\: http://e/p.png\n",
            ),
            ("[x](javascript:alert(1))", "[x]\\(javascript:alert(1))\n"),
            ("[x]( &#106;avascript:1)", "[x]\\( &#106;avascript:1)\n"),
            ("[x](<javascript:1>)", "[x]\\(&lt;javascript:1>)\n"),
            ("$a<b$", "$a\\lt b$\n"),
            ("$![x](u)$", "$! [x] (u)$\n"),
        ] {
            assert_eq!(md(body), file, "{body}");
        }
    }

    #[test]
    fn viewers_cannot_disagree_about_where_code_is() {
        for (body, file) in [
            // A lone backtick would pair with the next line's.
            ("a ` b\n`<img>`", "a \\` b\n`<img>`\n"),
            // A table ends the cell inside the code.
            ("| ` | <img src=x> ` |", "|  | &lt;img src=x>  |\n"),
            // A formula may be read before the code.
            ("$a `b$ <img>`", "$a 'b$ &lt;img>\\`\n"),
            ("x `$ <img>`", "x \\$ &lt;img>\n"),
            ("[a `]: javascript:1`", "[a ]\\: javascript:1\n"),
            (
                "!`[a](http://e/p.png)|<b>`",
                "!\\[a](http://e/p.png)|&lt;b>\n",
            ),
            ("use `d[1]: 2`", "use `d[1]: 2`\n"),
            // A bare address reaches to the next blank.
            ("http://e/`a<img>`", "http://e/a&lt;img>\n"),
            (
                "$$ open\n```\n<img>\n```",
                "\\$\\$ open\n\n```\n<img>\n```\n",
            ),
            // A fence in a quote is not recognised: its text is escaped.
            (
                "> ```\n> <b>\n> ```",
                "> \\`\\`\\`\n> &lt;b>\n> \\`\\`\\`\n",
            ),
        ] {
            assert_eq!(md(body), file, "{body}");
        }
    }

    #[test]
    fn a_drawing_is_named_where_it_stood() {
        let at = "Привет 👋".encode_utf16().count();
        let a = json!({"visuals": [
            {"at": 9999, "block": {"kind": "function_plot", "title": "Last"}},
            {"at": at, "block": {"kind": "svg", "title": "A `x` <b> [y]\n$z", "svg": "<svg/>"}},
            {"at": 1, "block": {"kind": "failed"}},
            {"at": 1, "block": {"kind": "scene_update"}},
            {"at": -1, "block": {"kind": "svg", "title": "no"}},
            "junk",
        ]});
        assert_eq!(
            reply("Привет 👋\n\nafter", Some(&a)),
            "Привет 👋\n\n[Drawing: A x &lt;b> y z]\n\nafter\n\n[Drawing: Last]\n"
        );
        for odd in [json!(null), json!([]), json!({"visuals": 3})] {
            assert_eq!(reply("x", Some(&odd)), "x\n");
        }
    }

    #[test]
    fn a_reply_full_of_openers_is_read_quickly() {
        for piece in [
            "`", "` ``", "$", "$a", "$$ ", "\\(", "\\[", "```\n", "![", "](", "\n\n", "<", "[[1:",
        ] {
            let long = piece.repeat(200_000 / piece.len());
            let start = std::time::Instant::now();
            let _ = md(&long);
            assert!(start.elapsed().as_secs() < 5, "{piece}");
        }
    }
}
