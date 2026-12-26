//! SVG from a model is hostile input. Nothing of it is passed on: the text is read by a small
//! strict parser and a new SVG is written from what the allowlists name. Elements outside the
//! list go with everything inside them; attributes outside the list, and values that do not
//! have exactly the form of their attribute, are left out. A text that is not well formed, or
//! uses a construct a diagram never needs (DOCTYPE, entities, CDATA, processing
//! instructions), is refused as a whole.
//!
//! `title` and `desc` are not allowed: inside HTML they switch the parser back to HTML, which
//! is how sanitized SVG has been turned into script before.

use atlas_core::digest::sha256_hex;

/// Largest SVG read, in bytes.
pub const MAX_SVG_BYTES: usize = 32 * 1024;
/// Most elements kept.
pub const MAX_ELEMENTS: usize = 600;
/// Deepest nesting read.
pub const MAX_DEPTH: usize = 24;

/// Why an SVG is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SvgError {
    /// Larger than [`MAX_SVG_BYTES`], [`MAX_ELEMENTS`] or [`MAX_DEPTH`].
    TooLarge,
    /// Not well formed.
    Malformed,
    /// DOCTYPE, an entity, CDATA or a processing instruction.
    Forbidden,
    /// The root is not `svg`, or it has no usable `viewBox` or size.
    Root,
    /// No drawing is left.
    Empty,
}

/// The elements kept inside the root, and whether each draws something.
const ELEMENTS: &[(&str, bool)] = &[
    ("g", false),
    ("defs", false),
    ("marker", false),
    ("path", true),
    ("circle", true),
    ("ellipse", true),
    ("rect", true),
    ("line", true),
    ("polyline", true),
    ("polygon", true),
    ("text", true),
    ("tspan", false),
];

/// The form of an attribute's value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    /// One number with an optional unit.
    Length,
    /// Numbers with units, spaces and commas.
    Lengths,
    /// Path data.
    Path,
    /// `translate(…) rotate(…) …`.
    Transform,
    /// A colour: a name, `#hex`, `rgb()`, `hsl()`.
    Color,
    /// One of these words.
    Word(&'static [&'static str]),
    /// Font names.
    Font,
    /// A marker's own name.
    Id,
    /// `url(#name)` of a marker in this SVG.
    MarkerRef,
}

const ATTRIBUTES: &[(&str, Form)] = &[
    ("x", Form::Lengths),
    ("y", Form::Lengths),
    ("dx", Form::Lengths),
    ("dy", Form::Lengths),
    ("x1", Form::Length),
    ("y1", Form::Length),
    ("x2", Form::Length),
    ("y2", Form::Length),
    ("cx", Form::Length),
    ("cy", Form::Length),
    ("r", Form::Length),
    ("rx", Form::Length),
    ("ry", Form::Length),
    ("width", Form::Length),
    ("height", Form::Length),
    ("d", Form::Path),
    ("points", Form::Lengths),
    ("transform", Form::Transform),
    ("fill", Form::Color),
    ("stroke", Form::Color),
    ("fill-opacity", Form::Length),
    ("stroke-opacity", Form::Length),
    ("opacity", Form::Length),
    ("fill-rule", Form::Word(&["nonzero", "evenodd"])),
    ("stroke-width", Form::Length),
    ("stroke-dasharray", Form::Lengths),
    ("stroke-dashoffset", Form::Length),
    ("stroke-linecap", Form::Word(&["butt", "round", "square"])),
    ("stroke-linejoin", Form::Word(&["miter", "round", "bevel"])),
    ("font-size", Form::Length),
    ("font-family", Form::Font),
    (
        "font-weight",
        Form::Word(&[
            "normal", "bold", "bolder", "lighter", "100", "200", "300", "400", "500", "600", "700",
            "800", "900",
        ]),
    ),
    ("font-style", Form::Word(&["normal", "italic", "oblique"])),
    ("text-anchor", Form::Word(&["start", "middle", "end"])),
    (
        "dominant-baseline",
        Form::Word(&[
            "auto",
            "middle",
            "central",
            "hanging",
            "alphabetic",
            "mathematical",
            "text-before-edge",
            "text-after-edge",
        ]),
    ),
    // No `marker-mid`: a line of thousands of points would draw its marker at each of them.
    ("marker-start", Form::MarkerRef),
    ("marker-end", Form::MarkerRef),
];

/// Attributes of a `marker` element only.
const MARKER_ATTRIBUTES: &[(&str, Form)] = &[
    ("id", Form::Id),
    ("viewBox", Form::Lengths),
    ("refX", Form::Length),
    ("refY", Form::Length),
    ("markerWidth", Form::Length),
    ("markerHeight", Form::Length),
    (
        "markerUnits",
        Form::Word(&["strokeWidth", "userSpaceOnUse"]),
    ),
    ("orient", Form::Word(&["auto", "auto-start-reverse"])),
];

/// A number with an optional unit; returns the number.
fn length(s: &str) -> Option<f64> {
    let digits = ["px", "em", "pt", "%"]
        .iter()
        .find_map(|u| s.strip_suffix(u))
        .unwrap_or(s);
    if digits.is_empty()
        || !digits
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'+' | b'-' | b'.' | b'e' | b'E'))
    {
        return None;
    }
    digits.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn lengths(s: &str) -> Option<Vec<f64>> {
    s.split([' ', ',', '\n', '\t', '\r'])
        .filter(|p| !p.is_empty())
        .map(length)
        .collect::<Option<Vec<_>>>()
        .filter(|v| !v.is_empty())
}

fn is_path(s: &str) -> bool {
    s.trim_start().starts_with(['M', 'm'])
        && s.chars().all(|c| {
            c.is_ascii_digit()
                || "MmLlHhVvCcSsQqTtAaZz".contains(c)
                || matches!(
                    c,
                    '+' | '-' | '.' | ',' | 'e' | 'E' | ' ' | '\n' | '\t' | '\r'
                )
        })
}

/// `name(numbers)` with one of `names`; returns what follows it.
fn call<'a>(s: &'a str, names: &[&str]) -> Option<&'a str> {
    let (name, rest) = s.split_once('(')?;
    let (args, rest) = rest.split_once(')')?;
    (names.contains(&name.trim()) && lengths(args).is_some()).then_some(rest)
}

fn is_transform(s: &str) -> bool {
    let mut rest = s.trim();
    if rest.is_empty() {
        return false;
    }
    while !rest.is_empty() {
        let Some(after) = call(
            rest,
            &["translate", "scale", "rotate", "skewX", "skewY", "matrix"],
        ) else {
            return false;
        };
        rest = after.trim_start_matches([' ', ',', '\n', '\t', '\r']);
    }
    true
}

fn is_color(s: &str) -> bool {
    if let Some(hex) = s.strip_prefix('#') {
        return matches!(hex.len(), 3 | 4 | 6 | 8) && hex.bytes().all(|b| b.is_ascii_hexdigit());
    }
    let named = !s.is_empty() && s.len() <= 24 && s.bytes().all(|b| b.is_ascii_alphabetic());
    named || call(s, &["rgb", "rgba", "hsl", "hsla"]).is_some_and(str::is_empty)
}

fn is_font(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b' ' | b',' | b'-'))
}

fn is_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 40
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

/// The value to write for an attribute, when it has the form the attribute needs. Names are
/// prefixed, so a diagram can neither collide with the page nor with another diagram.
fn checked(form: Form, value: &str, prefix: &str) -> Option<String> {
    let v = value.trim();
    let ok = match form {
        Form::Length => length(v).is_some(),
        Form::Lengths => lengths(v).is_some(),
        Form::Path => is_path(v),
        Form::Transform => is_transform(v),
        Form::Color => is_color(v),
        Form::Word(words) => words.contains(&v),
        Form::Font => is_font(v),
        Form::Id => return is_name(v).then(|| format!("{prefix}{v}")),
        Form::MarkerRef => {
            let name = v.strip_prefix("url(#")?.strip_suffix(')')?;
            return is_name(name).then(|| format!("url(#{prefix}{name})"));
        }
    };
    ok.then(|| v.to_owned())
}

/// Decodes the predefined and numeric references; any other entity is refused.
fn unescape(s: &str) -> Result<String, SvgError> {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let (name, after) = rest[i + 1..].split_once(';').ok_or(SvgError::Malformed)?;
        let c = match name {
            "lt" => '<',
            "gt" => '>',
            "amp" => '&',
            "quot" => '"',
            "apos" => '\'',
            _ => {
                let digits = name.strip_prefix('#').ok_or(SvgError::Forbidden)?;
                let code = match digits.strip_prefix(['x', 'X']) {
                    Some(hex) => u32::from_str_radix(hex, 16),
                    None => digits.parse(),
                };
                code.ok()
                    .and_then(char::from_u32)
                    .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
                    .ok_or(SvgError::Malformed)?
            }
        };
        out.push(c);
        rest = after;
    }
    out.push_str(rest);
    Ok(out)
}

fn escape(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
}

type Attrs = Vec<(String, String)>;

/// A start tag after its `<`: name, attributes, whether it closes itself, and what follows.
fn start_tag(s: &str) -> Result<(&str, Attrs, bool, &str), SvgError> {
    let name_end = s
        .find(|c: char| c.is_whitespace() || matches!(c, '/' | '>'))
        .ok_or(SvgError::Malformed)?;
    let (name, mut rest) = s.split_at(name_end);
    if !name.starts_with(|c: char| c.is_ascii_alphabetic())
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ':' | '.'))
    {
        return Err(SvgError::Malformed);
    }
    let mut attrs: Attrs = Vec::new();
    loop {
        let trimmed = rest.trim_start();
        if let Some(after) = trimmed.strip_prefix("/>") {
            return Ok((name, attrs, true, after));
        }
        if let Some(after) = trimmed.strip_prefix('>') {
            return Ok((name, attrs, false, after));
        }
        // Attributes are separated by white space.
        if trimmed.len() == rest.len() {
            return Err(SvgError::Malformed);
        }
        let (key, after) = trimmed.split_once('=').ok_or(SvgError::Malformed)?;
        let key = key.trim_end();
        if key.is_empty()
            || key
                .chars()
                .any(|c| c.is_whitespace() || matches!(c, '<' | '>' | '/' | '"' | '\'' | '&'))
            || attrs.iter().any(|(k, _)| k == key)
        {
            return Err(SvgError::Malformed);
        }
        let after = after.trim_start();
        let quote = after
            .chars()
            .next()
            .filter(|c| matches!(c, '"' | '\''))
            .ok_or(SvgError::Malformed)?;
        let (value, after) = after[1..].split_once(quote).ok_or(SvgError::Malformed)?;
        if value.contains('<') {
            return Err(SvgError::Malformed);
        }
        attrs.push((key.to_owned(), unescape(value)?));
        rest = after;
    }
}

/// The root's `viewBox`, or one made from its width and height.
fn view_box(attrs: &Attrs) -> Option<[f64; 4]> {
    let get = |k: &str| attrs.iter().find(|(n, _)| n == k).map(|(_, v)| v.trim());
    let b: [f64; 4] = match get("viewBox") {
        Some(v) => lengths(v)?.try_into().ok()?,
        None => [0.0, 0.0, length(get("width")?)?, length(get("height")?)?],
    };
    (b[2] > 0.0 && b[3] > 0.0 && b.iter().all(|v| v.abs() <= 1e6)).then_some(b)
}

/// Text outside the root: only white space.
fn blank(s: &str) -> Result<(), SvgError> {
    if s.trim().is_empty() {
        Ok(())
    } else {
        Err(SvgError::Malformed)
    }
}

/// An open element.
struct Open {
    name: String,
    /// Written to the output (false inside a dropped element).
    kept: bool,
}

/// Rebuilds `input` from the allowlists. The result is one `svg` element with a `viewBox` and
/// no size of its own.
pub fn sanitize(input: &str) -> Result<String, SvgError> {
    if input.len() > MAX_SVG_BYTES {
        return Err(SvgError::TooLarge);
    }
    let prefix = format!("av{}-", &sha256_hex(input.as_bytes())[..8]);
    let mut out = String::new();
    let mut open: Vec<Open> = Vec::new();
    let (mut started, mut elements, mut drawn) = (false, 0usize, false);
    let mut rest = input;
    while let Some(i) = rest.find('<') {
        let (text, tag) = rest.split_at(i);
        write_text(text, &open, &mut out)?;
        let tag = &tag[1..];
        if let Some(comment) = tag.strip_prefix("!--") {
            rest = comment.split_once("-->").ok_or(SvgError::Malformed)?.1;
        } else if tag.starts_with(['!', '?']) {
            return Err(SvgError::Forbidden);
        } else if let Some(end) = tag.strip_prefix('/') {
            let (name, after) = end.split_once('>').ok_or(SvgError::Malformed)?;
            let top = open.pop().ok_or(SvgError::Malformed)?;
            if top.name != name.trim_end() {
                return Err(SvgError::Malformed);
            }
            if top.kept {
                out.push_str(&format!("</{}>", top.name));
            }
            rest = after;
        } else {
            let (name, attrs, closed, after) = start_tag(tag)?;
            rest = after;
            let kept = if let Some(parent) = open.last() {
                let element = ELEMENTS.iter().find(|(n, _)| *n == name);
                if parent.kept
                    && let Some((_, draws)) = element
                {
                    elements += 1;
                    drawn |= draws;
                    let in_marker = name == "marker" || open.iter().any(|o| o.name == "marker");
                    write_element(name, &attrs, &prefix, in_marker, &mut out);
                    true
                } else {
                    false
                }
            } else {
                if started || name != "svg" {
                    return Err(SvgError::Root);
                }
                started = true;
                let [x, y, w, h] = view_box(&attrs).ok_or(SvgError::Root)?;
                out.push_str(&format!(
                    "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{x} {y} {w} {h}\""
                ));
                // Presentation the children inherit, without the root's own size.
                let inherited: Attrs = attrs
                    .into_iter()
                    .filter(|(k, _)| k.contains('-') || k == "fill" || k == "stroke")
                    .collect();
                write_attributes("svg", &inherited, &prefix, false, &mut out);
                true
            };
            if elements > MAX_ELEMENTS || open.len() >= MAX_DEPTH {
                return Err(SvgError::TooLarge);
            }
            if closed {
                if kept {
                    out.push_str("/>");
                }
            } else {
                if kept {
                    out.push('>');
                }
                open.push(Open {
                    name: name.to_owned(),
                    kept,
                });
            }
        }
    }
    blank(rest)?;
    if !open.is_empty() {
        return Err(SvgError::Malformed);
    }
    if !started {
        return Err(SvgError::Root);
    }
    if !drawn {
        return Err(SvgError::Empty);
    }
    Ok(out)
}

fn write_text(text: &str, open: &[Open], out: &mut String) -> Result<(), SvgError> {
    let Some(parent) = open.last() else {
        return blank(text);
    };
    let text = unescape(text)?;
    if parent.kept && matches!(parent.name.as_str(), "text" | "tspan") {
        escape(&text, out);
    }
    Ok(())
}

/// Markers do not use markers (`in_marker`): each level would multiply the drawing, and a few
/// levels stop the window. `none` also ends what the marker would inherit from around it.
fn write_element(name: &str, attrs: &Attrs, prefix: &str, in_marker: bool, out: &mut String) {
    out.push('<');
    out.push_str(name);
    write_attributes(name, attrs, prefix, in_marker, out);
    if name == "marker" {
        out.push_str(" marker-start=\"none\" marker-end=\"none\"");
    }
}

fn write_attributes(element: &str, attrs: &Attrs, prefix: &str, in_marker: bool, out: &mut String) {
    let own: &[(&str, Form)] = if element == "marker" {
        MARKER_ATTRIBUTES
    } else {
        &[]
    };
    for (key, value) in attrs {
        let form = own.iter().chain(ATTRIBUTES).find(|(k, _)| k == key);
        if let Some((k, form)) = form
            && !(in_marker && *form == Form::MarkerRef)
            && let Some(v) = checked(*form, value, prefix)
        {
            out.push_str(&format!(" {k}=\""));
            escape(&v, out);
            out.push('"');
        }
    }
}
