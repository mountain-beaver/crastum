//! Splits a streamed reply into Markdown text and `atlas-visual` blocks while it arrives.
//!
//! Text passes through at once. A line is held back only while it may still open a code
//! fence, so the learner never sees a piece of a visual block. Fences of other code blocks
//! are tracked, so an `atlas-visual` example inside a longer fence stays code.

use atlas_core::scene::SceneKind;

use super::visual::{
    MAX_FAILED_VISUALS, MAX_VISUALS, MAX_VISUALS_BYTES, PlacedVisual, VisualBlock, parse_visual,
};

/// Info string of a visual block.
pub const VISUAL_INFO: &str = "atlas-visual";
/// Largest visual block read, in bytes; a longer one is dropped.
pub const MAX_BLOCK_BYTES: usize = 48 * 1024;
/// Longest line start held back while it looks like a fence.
const MAX_HELD_BYTES: usize = 256;
/// Deepest indentation of a fence (a block inside a nested list).
const MAX_INDENT: usize = 8;

/// A piece of the reply.
#[derive(Debug, Clone, PartialEq)]
pub enum Piece {
    /// Markdown text.
    Text(String),
    /// A checked visual.
    Visual(PlacedVisual),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Fence {
    mark: char,
    len: usize,
}

#[derive(Debug)]
enum State {
    Text,
    /// Inside an ordinary code block.
    Code(Fence),
    /// Inside a visual block: its content so far, and whether it grew too large.
    Visual {
        fence: Fence,
        json: String,
        too_large: bool,
    },
}

/// The splitter of one reply.
#[derive(Debug)]
pub struct ReplySplitter {
    scene: Option<SceneKind>,
    state: State,
    /// The current line as far as it is held back.
    held: String,
    /// The current line has been let through; the rest of it follows at once.
    passing: bool,
    text: String,
    /// Length of `text` in UTF-16 units.
    units: usize,
    visuals: Vec<PlacedVisual>,
    good_visuals: usize,
    failed_visuals: usize,
    visual_bytes: usize,
}

/// The fence a line starts with, and what follows it.
fn fence_of(line: &str) -> Option<(Fence, &str)> {
    let rest = line.trim_start_matches([' ', '\t']);
    if line.len() - rest.len() > MAX_INDENT {
        return None;
    }
    let mark = rest.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let after = rest.trim_start_matches(mark);
    let len = rest.len() - after.len();
    (len >= 3).then_some((Fence { mark, len }, after))
}

/// Whether more text could still turn this line start into a fence.
fn may_be_fence(line: &str) -> bool {
    if line.len() > MAX_HELD_BYTES {
        return false;
    }
    let rest = line.trim_start_matches([' ', '\t']);
    if line.len() - rest.len() > MAX_INDENT {
        return false;
    }
    match rest.chars().next() {
        None => true,
        Some(mark @ ('`' | '~')) => {
            let after = rest.trim_start_matches(mark);
            after.is_empty() || rest.len() - after.len() >= 3
        }
        Some(_) => false,
    }
}

fn closes(open: Fence, line: &str) -> bool {
    fence_of(line).is_some_and(|(f, after)| {
        f.mark == open.mark && f.len >= open.len && after.trim().is_empty()
    })
}

impl ReplySplitter {
    /// A splitter for a reply in a chat beside `scene`.
    pub fn new(scene: Option<SceneKind>) -> ReplySplitter {
        ReplySplitter {
            scene,
            state: State::Text,
            held: String::new(),
            passing: false,
            text: String::new(),
            units: 0,
            visuals: Vec::new(),
            good_visuals: 0,
            failed_visuals: 0,
            visual_bytes: 0,
        }
    }

    fn emit(&mut self, s: &str, out: &mut Vec<Piece>) {
        if s.is_empty() {
            return;
        }
        self.text.push_str(s);
        self.units += s.encode_utf16().count();
        match out.last_mut() {
            Some(Piece::Text(t)) => t.push_str(s),
            _ => out.push(Piece::Text(s.to_owned())),
        }
    }

    fn emit_failed(&mut self, out: &mut Vec<Piece>) {
        if self.failed_visuals >= MAX_FAILED_VISUALS {
            return;
        }
        self.failed_visuals += 1;
        let placed = PlacedVisual {
            at: self.units,
            block: VisualBlock::Failed,
        };
        self.visuals.push(placed.clone());
        out.push(Piece::Visual(placed));
    }

    fn close_visual(&mut self, json: &str, out: &mut Vec<Piece>) {
        if self.good_visuals >= MAX_VISUALS {
            self.emit_failed(out);
            return;
        }
        let Ok(block) = parse_visual(json, self.scene) else {
            self.emit_failed(out);
            return;
        };
        let bytes = serde_json::to_string(&block).map_or(usize::MAX, |s| s.len());
        if bytes > MAX_VISUALS_BYTES - self.visual_bytes {
            self.emit_failed(out);
            return;
        }
        self.good_visuals += 1;
        self.visual_bytes += bytes;
        let placed = PlacedVisual {
            at: self.units,
            block,
        };
        self.visuals.push(placed.clone());
        out.push(Piece::Visual(placed));
    }

    /// Takes the held line (complete, or a start that is no longer held) as text.
    fn release(&mut self, out: &mut Vec<Piece>) {
        let line = std::mem::take(&mut self.held);
        match (&self.state, fence_of(&line)) {
            (State::Code(open), _) if closes(*open, &line) => self.state = State::Text,
            // Backticks after a backtick fence make it inline code, not a block.
            (State::Text, Some((f, info))) if f.mark == '~' || !info.contains('`') => {
                if info.split_whitespace().next() == Some(VISUAL_INFO) {
                    self.state = State::Visual {
                        fence: f,
                        json: String::new(),
                        too_large: false,
                    };
                    return;
                }
                self.state = State::Code(f);
            }
            _ => {}
        }
        self.emit(&line, out);
    }

    /// Adds a piece of the reply; returns what can be shown now. Control characters other
    /// than line breaks and tabs are left out (a stored message holds none).
    pub fn push(&mut self, piece: &str) -> Vec<Piece> {
        let mut out = Vec::new();
        for c in piece
            .chars()
            .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        {
            self.take(c, &mut out);
        }
        out
    }

    fn take(&mut self, c: char, out: &mut Vec<Piece>) {
        if let State::Visual {
            fence,
            json,
            too_large,
        } = &mut self.state
        {
            // `held` is the current line; it joins the content when it is complete.
            if self.held.len() + json.len() < MAX_BLOCK_BYTES {
                self.held.push(c);
            } else {
                *too_large = true;
                if c == '\n' {
                    // Room for the closing fence of a block that is dropped anyway.
                    json.clear();
                    self.held.clear();
                }
                return;
            }
            if c != '\n' {
                return;
            }
            if closes(*fence, &self.held) {
                let (json, dropped) = (std::mem::take(json), *too_large);
                self.held.clear();
                self.state = State::Text;
                if dropped {
                    self.emit_failed(out);
                } else {
                    self.close_visual(&json, out);
                }
            } else {
                json.push_str(&std::mem::take(&mut self.held));
            }
            return;
        }
        if self.passing {
            let mut buf = [0u8; 4];
            self.emit(c.encode_utf8(&mut buf), out);
            self.passing = c != '\n';
            return;
        }
        self.held.push(c);
        if c == '\n' {
            self.release(out);
        } else if !may_be_fence(&self.held) {
            self.release(out);
            self.passing = true;
        }
    }

    /// The reply ended. `complete`: the provider finished it, so a last visual block without
    /// its closing fence is still read; otherwise a half-received block is dropped.
    pub fn finish(&mut self, complete: bool) -> Vec<Piece> {
        let mut out = Vec::new();
        let last = std::mem::take(&mut self.held);
        match std::mem::replace(&mut self.state, State::Text) {
            State::Visual {
                fence,
                mut json,
                too_large,
            } => {
                let closed = closes(fence, &last);
                if !closed {
                    json.push_str(&last);
                }
                if closed || complete {
                    if too_large {
                        self.emit_failed(&mut out);
                    } else {
                        self.close_visual(&json, &mut out);
                    }
                }
            }
            state => {
                let opener = matches!(state, State::Text)
                    && fence_of(&last).is_some_and(|(_, info)| {
                        let word = info.trim();
                        // A cut-off opening line is no text either.
                        !word.is_empty()
                            && (word == VISUAL_INFO || (!complete && VISUAL_INFO.starts_with(word)))
                    });
                if !opener {
                    self.emit(&last, &mut out);
                }
            }
        }
        out
    }

    /// The text so far, without visual blocks.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The text and the visuals.
    pub fn into_parts(self) -> (String, Vec<PlacedVisual>) {
        (self.text, self.visuals)
    }
}
