//! Content digests. SHA-256 in lowercase hex, identical on every target.

use std::io::{BufWriter, Write};

use sha2::{Digest, Sha256};

/// SHA-256 of `bytes` as 64 lowercase hex characters.
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// [`sha256_hex`] of the compact JSON of `value`, without ever holding that JSON whole: a
/// backup is tens of megabytes, and writing it out only to hash it doubles the memory.
pub fn sha256_hex_json<T: serde::Serialize + ?Sized>(
    value: &T,
) -> Result<String, serde_json::Error> {
    struct Hashed(Sha256);
    impl Write for Hashed {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.update(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    // The serializer writes many tiny pieces; the buffer hands the hash whole blocks.
    let mut out = BufWriter::with_capacity(16 * 1024, Hashed(Sha256::new()));
    serde_json::to_writer(&mut out, value)?;
    let hashed = out
        .into_inner()
        .map_err(|e| serde_json::Error::io(e.into_error()))?;
    Ok(hex(&hashed.0.finalize()))
}

fn hex(hash: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for b in hash {
        out.push(char::from(HEX[usize::from(b >> 4)]));
        out.push(char::from(HEX[usize::from(b & 0x0f)]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn the_streamed_digest_is_the_digest_of_the_compact_json() {
        // Longer than the buffer several times over, with escapes and non-ASCII text.
        let value: Vec<(u32, String)> = (0..2000).map(|i| (i, "\"π\n".repeat(20))).collect();
        let text = serde_json::to_string(&value).unwrap();
        assert!(text.len() > 64 * 1024);
        assert_eq!(
            sha256_hex_json(&value).unwrap(),
            sha256_hex(text.as_bytes())
        );
        assert_eq!(sha256_hex_json(&()).unwrap(), sha256_hex(b"null"));
    }
}
