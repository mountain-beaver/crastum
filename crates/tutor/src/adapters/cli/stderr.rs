//! Bounded stderr reader keeping the first half and last half of [`MAX_STDERR_BYTES`].

use tokio::io::AsyncReadExt;
use tokio::process::ChildStderr;

use super::MAX_STDERR_BYTES;

/// Bounded stderr collector that keeps the first `half` bytes and the last `half` bytes.
struct StderrCap {
    half: usize,
    head: Vec<u8>,
    tail: Vec<u8>,
    tail_pos: usize,
    dropped: bool,
}

impl StderrCap {
    fn new(cap: usize) -> Self {
        Self {
            half: cap / 2,
            head: Vec::new(),
            tail: Vec::new(),
            tail_pos: 0,
            dropped: false,
        }
    }

    fn push(&mut self, mut bytes: &[u8]) {
        if self.half == 0 || bytes.is_empty() {
            return;
        }
        if self.head.len() < self.half {
            let take = (self.half - self.head.len()).min(bytes.len());
            self.head.extend_from_slice(&bytes[..take]);
            bytes = &bytes[take..];
        }
        if bytes.is_empty() {
            return;
        }
        if bytes.len() >= self.half {
            self.dropped |= !self.tail.is_empty() || bytes.len() > self.half;
            self.tail.clear();
            self.tail
                .extend_from_slice(&bytes[bytes.len() - self.half..]);
            self.tail_pos = 0;
            return;
        }
        if !self.dropped && self.tail.len() + bytes.len() <= self.half {
            self.tail.extend_from_slice(bytes);
            return;
        }
        if self.tail.len() < self.half {
            let fit = self.half - self.tail.len();
            self.tail.extend_from_slice(&bytes[..fit]);
            bytes = &bytes[fit..];
            self.tail_pos = 0;
            self.dropped = true;
        }
        self.dropped |= !bytes.is_empty();
        let first = (self.half - self.tail_pos).min(bytes.len());
        self.tail[self.tail_pos..self.tail_pos + first].copy_from_slice(&bytes[..first]);
        let rem = bytes.len() - first;
        if rem > 0 {
            self.tail[..rem].copy_from_slice(&bytes[first..]);
        }
        self.tail_pos = (self.tail_pos + bytes.len()) % self.half;
    }

    fn finish(self, buf: &mut Vec<u8>) {
        buf.extend_from_slice(&self.head);
        if !self.tail.is_empty() {
            // Separate head and tail when middle bytes were dropped so line matches stay clean.
            if self.dropped {
                buf.push(b'\n');
            }
            buf.extend_from_slice(&self.tail[self.tail_pos..]);
            buf.extend_from_slice(&self.tail[..self.tail_pos]);
        }
    }
}

/// Keeps the first half and the last half of [`MAX_STDERR_BYTES`] in `buf` and drains the rest.
pub(super) async fn read_stderr(stderr: &mut ChildStderr, buf: &mut Vec<u8>) {
    let mut cap = StderrCap::new(MAX_STDERR_BYTES);
    let mut chunk = [0u8; 4096];
    while let Ok(k) = stderr.read(&mut chunk).await {
        if k == 0 {
            break;
        }
        cap.push(&chunk[..k]);
    }
    cap.finish(buf);
}

#[cfg(test)]
mod tests {
    use super::StderrCap;

    #[test]
    fn stderr_cap_keeps_first_and_last_halves() {
        let mut cap = StderrCap::new(16);
        cap.push(b"01234567");
        cap.push(b"MIDDLE_DROPPED_BYTES");
        cap.push(b"abcdefgh");
        let mut out = Vec::new();
        cap.finish(&mut out);
        assert_eq!(out, b"01234567\nabcdefgh");

        // The tail filled exactly before the first byte is lost.
        let mut exact = StderrCap::new(16);
        for part in [b"01234567", b"old tail", b"new tail"] {
            exact.push(part);
        }
        exact.push(b"x");
        let mut out = Vec::new();
        exact.finish(&mut out);
        assert_eq!(out, b"01234567\new tailx");

        // Below the cap: no newline injected.
        let mut small = StderrCap::new(16);
        small.push(b"0123456789ab");
        let mut out = Vec::new();
        small.finish(&mut out);
        assert_eq!(out, b"0123456789ab");
    }
}
