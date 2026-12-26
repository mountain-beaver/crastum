//! Object names (docs/sync.md, "Bucket"). Numbers are zero-padded so that names sort in
//! numeric order; a name in any other shape is not ours.

const OPS: &str = "ops/";
const SNAPSHOTS: &str = "snapshots/";
const SUFFIX: &str = ".bin.enc";
const TS_WIDTH: usize = 13;
const SEQ_WIDTH: usize = 10;
const REV_WIDTH: usize = 10;

/// The parts of a batch name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchName {
    /// The device that wrote the batch.
    pub device: String,
    /// Its time, in milliseconds.
    pub ts_ms: u64,
    /// Its number, from 1.
    pub seq: u64,
}

/// `ops/<device>/<ts_ms>-<seq>.bin.enc`. Arguments outside the format (a bad device id, a
/// number wider than its padding) give a name that `parse_batch_key` refuses.
pub fn batch_key(device: &str, ts_ms: u64, seq: u64) -> String {
    format!("{OPS}{device}/{ts_ms:0TS_WIDTH$}-{seq:0SEQ_WIDTH$}{SUFFIX}")
}

/// The reverse of `batch_key`; `None` for anything else.
pub fn parse_batch_key(key: &str) -> Option<BatchName> {
    let rest = key.strip_prefix(OPS)?.strip_suffix(SUFFIX)?;
    let (device, numbers) = rest.split_once('/')?;
    let (ts_ms, seq) = numbers.split_once('-')?;
    let device_ok = (1..=64).contains(&device.len())
        && device
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    let ts_ms = padded(ts_ms, TS_WIDTH)?;
    let seq = padded(seq, SEQ_WIDTH)?;
    (device_ok && seq > 0).then(|| BatchName {
        device: device.to_owned(),
        ts_ms,
        seq,
    })
}

/// `snapshots/<rev>.bin.enc`.
pub fn snapshot_key(rev: u64) -> String {
    format!("{SNAPSHOTS}{rev:0REV_WIDTH$}{SUFFIX}")
}

/// The reverse of `snapshot_key`; `None` for anything else.
pub fn parse_snapshot_key(key: &str) -> Option<u64> {
    let rev = key.strip_prefix(SNAPSHOTS)?.strip_suffix(SUFFIX)?;
    padded(rev, REV_WIDTH)
}

fn padded(text: &str, width: usize) -> Option<u64> {
    if text.len() != width || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip_and_sort_by_number() {
        let key = batch_key("laptop-1", 1_700_000_000_000, 7);
        assert_eq!(key, "ops/laptop-1/1700000000000-0000000007.bin.enc");
        assert_eq!(
            parse_batch_key(&key),
            Some(BatchName {
                device: "laptop-1".into(),
                ts_ms: 1_700_000_000_000,
                seq: 7
            })
        );
        assert!(batch_key("d", 9, 9) < batch_key("d", 10, 10));
        assert_eq!(snapshot_key(3), "snapshots/0000000003.bin.enc");
        assert_eq!(parse_snapshot_key(&snapshot_key(3)), Some(3));
        let long = "a".repeat(64);
        assert!(parse_batch_key(&batch_key(&long, 0, 1)).is_some());
    }

    #[test]
    fn anything_else_is_refused() {
        let long = "a".repeat(65);
        for key in [
            "",
            "ops/d/1700000000000-0000000007",
            "ops/d/1700000000000-0000000007.bin.enc.bak",
            "ops/d/170000000000-0000000007.bin.enc",
            "ops/d/1700000000000-000000007.bin.enc",
            "ops/d/1700000000000-00000000007.bin.enc",
            "ops/d/+700000000000-0000000007.bin.enc",
            "ops/d/1700000000000-0000000000.bin.enc",
            "ops/D/1700000000000-0000000007.bin.enc",
            "ops/d_1/1700000000000-0000000007.bin.enc",
            "ops//1700000000000-0000000007.bin.enc",
            "ops/a/b/1700000000000-0000000007.bin.enc",
            "ops/../1700000000000-0000000007.bin.enc",
            "OPS/d/1700000000000-0000000007.bin.enc",
        ] {
            assert_eq!(parse_batch_key(key), None, "{key}");
        }
        assert_eq!(parse_batch_key(&batch_key(&long, 0, 1)), None);
        assert_eq!(
            parse_batch_key(&batch_key("d", 10_000_000_000_000, 1)),
            None
        );
        for key in [
            "snapshots/3.bin.enc",
            "snapshots/00000000003.bin.enc",
            "snapshots/x/0000000003.bin.enc",
            "snapshots/000000000a.bin.enc",
            "0000000003.bin.enc",
        ] {
            assert_eq!(parse_snapshot_key(key), None, "{key}");
        }
    }
}
