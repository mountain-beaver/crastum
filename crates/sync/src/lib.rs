//! Sync transport (docs/sync.md): end-to-end encryption of the objects, their names in the
//! bucket, and a small S3 client. Nothing here logs, and no error carries a secret, an
//! address or anything the bucket answered.
#![forbid(unsafe_code)]

pub mod crypto;
pub mod names;
pub mod s3;

/// Lowercase hexadecimal, as SigV4 and vault ids want it.
fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    bytes
        .iter()
        .flat_map(|b| [DIGITS[usize::from(b >> 4)], DIGITS[usize::from(b & 15)]])
        .map(char::from)
        .collect()
}
