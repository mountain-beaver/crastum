//! Byte-stream decoding shared by the adapters. Lines are split on bytes and decoded as
//! UTF-8 only when complete, so a multi-byte character split across network chunks or
//! pipe reads is reassembled, and an invalid sequence is a protocol error, not a panic.

use super::AdapterError;

/// Longest accepted line (one SSE data line, one JSON event), and largest SSE event.
pub const MAX_LINE_BYTES: usize = 256 * 1024;

/// Splits a byte stream into UTF-8 lines (without `\n` or `\r\n`).
///
/// Every line, complete or not, is capped at [`MAX_LINE_BYTES`] (without its terminator),
/// also when it arrives whole inside one chunk. The work per chunk is linear in the chunk:
/// one cursor walks the buffer and the consumed prefix is removed once per call, not once
/// per line.
#[derive(Debug, Default)]
pub struct LineSplitter {
    buf: Vec<u8>,
    /// Bytes at the start of `buf` already known to hold no `\n` (the partial line of the
    /// previous call), so a long line fed in small pieces is not rescanned.
    scanned: usize,
}

impl LineSplitter {
    /// A new splitter.
    pub fn new() -> LineSplitter {
        LineSplitter::default()
    }

    /// Adds bytes; returns the lines they complete.
    pub fn push(&mut self, bytes: &[u8]) -> Result<Vec<String>, AdapterError> {
        self.buf.extend_from_slice(bytes);
        let too_long = || AdapterError::Malformed {
            what: "line_too_long",
        };
        let mut lines = Vec::new();
        let mut start = 0usize;
        let mut from = self.scanned;
        while let Some(rel) = self.buf[from..].iter().position(|b| *b == b'\n') {
            let end = from + rel;
            let mut line = &self.buf[start..end];
            if line.last() == Some(&b'\r') {
                line = &line[..line.len() - 1];
            }
            if line.len() > MAX_LINE_BYTES {
                return Err(too_long());
            }
            lines.push(decode(line.to_vec())?);
            start = end + 1;
            from = start;
        }
        self.buf.drain(..start);
        if self.buf.len() > MAX_LINE_BYTES {
            return Err(too_long());
        }
        self.scanned = self.buf.len();
        Ok(lines)
    }

    /// The unterminated rest at the end of the stream, if any.
    pub fn finish(&mut self) -> Result<Option<String>, AdapterError> {
        if self.buf.is_empty() {
            return Ok(None);
        }
        self.scanned = 0;
        let mut rest = std::mem::take(&mut self.buf);
        if rest.last() == Some(&b'\r') {
            rest.pop();
        }
        decode(rest).map(Some)
    }
}

fn decode(bytes: Vec<u8>) -> Result<String, AdapterError> {
    String::from_utf8(bytes).map_err(|_| AdapterError::Malformed { what: "utf8" })
}

/// One server-sent event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SseEvent {
    /// `event:` field, if any.
    pub event: Option<String>,
    /// `data:` lines joined with `\n`.
    pub data: String,
}

/// Server-sent events from lines.
#[derive(Debug, Default)]
pub struct SseDecoder {
    event: Option<String>,
    data: Vec<String>,
    bytes: usize,
}

impl SseDecoder {
    /// A new decoder.
    pub fn new() -> SseDecoder {
        SseDecoder::default()
    }

    /// Feeds one line; returns an event when a blank line ends one. An event whose data
    /// lines together exceed [`MAX_LINE_BYTES`] is malformed.
    pub fn line(&mut self, line: &str) -> Result<Option<SseEvent>, AdapterError> {
        if line.is_empty() {
            return Ok(self.flush());
        }
        if line.starts_with(':') {
            return Ok(None);
        }
        let (field, value) = match line.split_once(':') {
            Some((f, v)) => (f, v.strip_prefix(' ').unwrap_or(v)),
            None => (line, ""),
        };
        match field {
            "event" => self.event = Some(value.to_string()),
            "data" => {
                self.bytes += value.len() + 1;
                if self.bytes > MAX_LINE_BYTES {
                    return Err(AdapterError::Malformed {
                        what: "event_too_long",
                    });
                }
                self.data.push(value.to_string());
            }
            _ => {}
        }
        Ok(None)
    }

    /// Ends the stream: an event without a final blank line is still delivered.
    pub fn flush(&mut self) -> Option<SseEvent> {
        self.bytes = 0;
        if self.data.is_empty() {
            self.event = None;
            return None;
        }
        Some(SseEvent {
            event: self.event.take(),
            data: std::mem::take(&mut self.data).join("\n"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_split_across_chunks() {
        let text = "y = −0.5 ✓\n".as_bytes();
        let mut s = LineSplitter::new();
        let mut lines = Vec::new();
        for b in text {
            lines.extend(s.push(&[*b]).unwrap());
        }
        assert_eq!(lines, ["y = −0.5 ✓"]);
        assert_eq!(s.finish().unwrap(), None);
    }

    #[test]
    fn invalid_utf8_and_long_lines() {
        let mut s = LineSplitter::new();
        assert!(matches!(
            s.push(b"\xff\xfe\n"),
            Err(AdapterError::Malformed { what: "utf8" })
        ));
        let mut s = LineSplitter::new();
        assert!(s.push(&vec![b'a'; MAX_LINE_BYTES + 1]).is_err());
        let mut s = LineSplitter::new();
        s.push(b"tail\r").unwrap();
        assert_eq!(s.finish().unwrap().as_deref(), Some("tail"));
    }

    #[test]
    fn an_over_long_complete_line_inside_one_chunk_is_refused() {
        let too_long = AdapterError::Malformed {
            what: "line_too_long",
        };
        // The cap applies to a complete line that arrives whole, with a newline after
        // it and more lines before and after.
        let mut chunk = b"ok\n".to_vec();
        chunk.extend(std::iter::repeat_n(b'a', MAX_LINE_BYTES + 1));
        chunk.extend_from_slice(b"\nafter\n");
        let mut s = LineSplitter::new();
        assert_eq!(s.push(&chunk).unwrap_err(), too_long);
        // Exactly at the cap is fine, with `\n` and with `\r\n`.
        for end in [&b"\n"[..], &b"\r\n"[..]] {
            let mut ok = vec![b'a'; MAX_LINE_BYTES];
            ok.extend_from_slice(end);
            let mut s = LineSplitter::new();
            assert_eq!(s.push(&ok).unwrap()[0].len(), MAX_LINE_BYTES);
        }
        // One byte over, split over two chunks, is refused as before.
        let mut s = LineSplitter::new();
        assert!(s.push(&vec![b'a'; MAX_LINE_BYTES]).unwrap().is_empty());
        assert_eq!(s.push(b"b\n").unwrap_err(), too_long);
    }

    #[test]
    fn a_long_line_fed_in_small_pieces_is_not_rescanned_and_still_split_right() {
        let mut s = LineSplitter::new();
        let mut out = Vec::new();
        let text = format!("{}\nsecond\r\n\nlast", "x".repeat(100_000));
        for piece in text.as_bytes().chunks(7) {
            out.extend(s.push(piece).unwrap());
        }
        assert_eq!(out.len(), 3);
        assert_eq!(out[0].len(), 100_000);
        assert_eq!((out[1].as_str(), out[2].as_str()), ("second", ""));
        assert_eq!(s.finish().unwrap().as_deref(), Some("last"));
    }

    #[test]
    fn two_hundred_thousand_short_lines_in_one_chunk_split_in_linear_time() {
        let mut chunk = Vec::new();
        for i in 0..200_000u32 {
            chunk.extend_from_slice(format!("l{i}\n").as_bytes());
        }
        let started = std::time::Instant::now();
        let mut s = LineSplitter::new();
        let lines = s.push(&chunk).unwrap();
        let took = started.elapsed();
        assert_eq!(lines.len(), 200_000);
        assert_eq!(lines[199_999], "l199999");
        assert!(took.as_millis() < 1000, "took {took:?}");
        assert_eq!(s.finish().unwrap(), None);
    }

    #[test]
    fn sse_events() {
        let mut d = SseDecoder::new();
        let mut out = Vec::new();
        for l in [
            ": ping",
            "event: delta",
            "data: {\"a\":1}",
            "data:2",
            "",
            "data: [DONE]",
        ] {
            out.extend(d.line(l).unwrap());
        }
        out.extend(d.flush());
        assert_eq!(
            out[0],
            SseEvent {
                event: Some("delta".into()),
                data: "{\"a\":1}\n2".into()
            }
        );
        assert_eq!(
            out[1],
            SseEvent {
                event: None,
                data: "[DONE]".into()
            }
        );
    }

    #[test]
    fn sse_event_size_is_capped() {
        let mut d = SseDecoder::new();
        let piece = "x".repeat(1000);
        let mut r = Ok(None);
        for _ in 0..(MAX_LINE_BYTES / 1000 + 1) {
            r = d.line(&format!("data: {piece}"));
            if r.is_err() {
                break;
            }
        }
        assert_eq!(
            r,
            Err(AdapterError::Malformed {
                what: "event_too_long"
            })
        );
        // Separate events of the same total size are fine.
        let mut d = SseDecoder::new();
        for _ in 0..(MAX_LINE_BYTES / 1000 + 1) {
            assert!(d.line(&format!("data: {piece}")).unwrap().is_none());
            assert!(d.line("").unwrap().is_some());
        }
    }

    #[test]
    fn crlf_and_many_lines_in_one_chunk() {
        let mut s = LineSplitter::new();
        let lines = s.push(b"a\r\nb\n\nc").unwrap();
        assert_eq!(lines, ["a", "b", ""]);
        assert_eq!(s.finish().unwrap().as_deref(), Some("c"));
    }
}
