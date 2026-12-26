//! Reading a backup: bounds first, then the header, then the whole file into its types.

use atlas_core::limits::check_json_limits;
use serde::Deserialize;
use serde::de::{IgnoredAny, MapAccess, SeqAccess, Visitor};

use super::{
    EXPORT_FORMAT, EXPORT_VERSION, ExportFile, MAX_EXPORT_BYTES, MAX_EXPORT_DEPTH,
    MAX_EXPORT_OBJECTS, MAX_EXPORT_VALUES, bad, data_digest,
};
use crate::{SCHEMA_VERSION, StoreError};

/// A header field: only what a check can use is kept, so a list or an object in its place
/// is read past without being built in memory.
#[derive(Default)]
enum Scalar {
    Text(String),
    Number(u64),
    #[default]
    Other,
}

impl<'de> Deserialize<'de> for Scalar {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Read;
        impl<'de> Visitor<'de> for Read {
            type Value = Scalar;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("any JSON value")
            }
            fn visit_str<E>(self, v: &str) -> Result<Scalar, E> {
                // Longer than any format name: not worth a copy.
                Ok(if v.len() <= 64 {
                    Scalar::Text(v.to_owned())
                } else {
                    Scalar::Other
                })
            }
            fn visit_u64<E>(self, v: u64) -> Result<Scalar, E> {
                Ok(Scalar::Number(v))
            }
            fn visit_i64<E>(self, _: i64) -> Result<Scalar, E> {
                Ok(Scalar::Other)
            }
            fn visit_f64<E>(self, _: f64) -> Result<Scalar, E> {
                Ok(Scalar::Other)
            }
            fn visit_bool<E>(self, _: bool) -> Result<Scalar, E> {
                Ok(Scalar::Other)
            }
            fn visit_unit<E>(self) -> Result<Scalar, E> {
                Ok(Scalar::Other)
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Scalar, A::Error> {
                while seq.next_element::<IgnoredAny>()?.is_some() {}
                Ok(Scalar::Other)
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Scalar, A::Error> {
                while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(Scalar::Other)
            }
        }
        d.deserialize_any(Read)
    }
}

/// What is read before the file as a whole.
#[derive(Deserialize)]
struct Header {
    #[serde(default)]
    format: Scalar,
    #[serde(default)]
    version: Scalar,
    #[serde(default)]
    schema: Scalar,
}

/// A JSON error as the learner is told: broken text, or JSON that is not an export (which
/// includes a field written twice).
fn unreadable(e: serde_json::Error) -> StoreError {
    if e.is_data() {
        bad("the file does not have the export structure")
    } else {
        bad("the file is not JSON")
    }
}

/// Refuses a file that is not an export, or one a newer build wrote.
fn check_header(text: &str) -> Result<(), StoreError> {
    let foreign = bad("the file is not a Crastum export");
    // A struct would also be read from an array, field by field.
    if !text.trim_start().starts_with('{') {
        serde_json::from_str::<IgnoredAny>(text).map_err(unreadable)?;
        return Err(foreign);
    }
    let head: Header = serde_json::from_str(text).map_err(unreadable)?;
    if !matches!(head.format, Scalar::Text(f) if f == EXPORT_FORMAT) {
        return Err(foreign);
    }
    let version = match head.version {
        Scalar::Number(v) if v > 0 => v,
        _ => return Err(bad("the version is missing")),
    };
    let newer = |found: u64, supported: u32| StoreError::NewerBackup {
        found: u32::try_from(found).unwrap_or(u32::MAX),
        supported,
    };
    if version > u64::from(EXPORT_VERSION) {
        return Err(newer(version, EXPORT_VERSION));
    }
    // A newer store schema is refused before the typed parse: its data may have fields
    // this build does not know, which must not read as a damaged file.
    match head.schema {
        Scalar::Number(s) if s > u64::from(SCHEMA_VERSION) => Err(newer(s, SCHEMA_VERSION)),
        _ => Ok(()),
    }
}

/// A bound of a backup that a text passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Excess {
    Bytes(usize),
    Values(usize),
    Objects(usize),
}

impl Excess {
    /// Why an export is not written: a count is never reported as a size in bytes.
    pub(super) fn refusal(self) -> StoreError {
        let too_many = |found, limit| StoreError::TooManyValues { found, limit };
        match self {
            Excess::Bytes(bytes) => StoreError::TooLarge {
                bytes,
                limit: MAX_EXPORT_BYTES,
            },
            Excess::Values(found) => too_many(found, MAX_EXPORT_VALUES),
            Excess::Objects(found) => too_many(found, MAX_EXPORT_OBJECTS),
        }
    }
}

/// Values and objects of a JSON text, counted in one pass without building anything: each
/// comma, list and object is one value. Malformed text is left to the parser.
fn shape(text: &str) -> (usize, usize) {
    let (mut values, mut objects) = (0, 0);
    let (mut in_string, mut escaped) = (false, false);
    for b in text.bytes() {
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            continue;
        }
        match b {
            b'"' => in_string = true,
            b',' | b'[' => values += 1,
            b'{' => {
                values += 1;
                objects += 1;
            }
            _ => {}
        }
    }
    (values, objects)
}

/// The first bound `text` passes, if any. The writer and the reader ask the same question,
/// so that no export is ever written that a restore would refuse.
pub(super) fn excess(text: &str) -> Option<Excess> {
    if text.len() > MAX_EXPORT_BYTES {
        return Some(Excess::Bytes(text.len()));
    }
    let (values, objects) = shape(text);
    if values > MAX_EXPORT_VALUES {
        return Some(Excess::Values(values));
    }
    (objects > MAX_EXPORT_OBJECTS).then_some(Excess::Objects(objects))
}

/// Parses an export file: size and depth limits, format and version before anything is
/// built (a newer file is reported as newer, not as malformed), then the count of values,
/// the typed parse and the digest. The text is read straight into the types: a tree of the
/// whole file would be a second copy of it.
pub fn parse_export(text: &str) -> Result<ExportFile, StoreError> {
    if text.len() > MAX_EXPORT_BYTES {
        return Err(bad("the file is too large"));
    }
    check_json_limits(text, MAX_EXPORT_BYTES, MAX_EXPORT_DEPTH)
        .map_err(|_| bad("the file is too large or too deeply nested"))?;
    check_header(text)?;
    // Before the typed parse, which builds the free parts of the file.
    if excess(text).is_some() {
        return Err(bad("the file holds more values than any backup"));
    }
    let file: ExportFile = serde_json::from_str(text).map_err(unreadable)?;
    if data_digest(&file.data)? != file.digest {
        return Err(bad("the digest does not match the content"));
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brackets_and_commas_inside_strings_are_not_values() {
        // A comma per further member, a list, an object; an escaped quote and backslash.
        assert_eq!(shape(r#"{"a,[{":"\",[{\\","b":[1,2,{}]}"#), (6, 2));
        assert_eq!(shape(""), (0, 0));
        assert_eq!(shape("7"), (0, 0));
    }

    #[test]
    fn a_bound_is_passed_one_value_after_it() {
        // A list of n numbers is n values: the list and n - 1 commas.
        let list = |n: usize| format!("[{}0]", "0,".repeat(n - 1));
        assert_eq!(excess(&list(MAX_EXPORT_VALUES)), None);
        assert_eq!(
            excess(&list(MAX_EXPORT_VALUES + 1)),
            Some(Excess::Values(MAX_EXPORT_VALUES + 1))
        );
        let objects = |n: usize| "{}".repeat(n);
        assert_eq!(excess(&objects(MAX_EXPORT_OBJECTS)), None);
        assert_eq!(
            excess(&objects(MAX_EXPORT_OBJECTS + 1)),
            Some(Excess::Objects(MAX_EXPORT_OBJECTS + 1))
        );
    }

    #[test]
    fn a_refused_count_is_not_reported_as_bytes() {
        for excess in [Excess::Values(7_000_000), Excess::Objects(1_000_001)] {
            let e = excess.refusal();
            assert_eq!(e.code(), "too_large");
            assert!(!e.to_string().contains("bytes"), "{e}");
            let detail = serde_json::to_value(&e).unwrap();
            assert_eq!(detail["error"], "too_many_values");
            assert!(detail.get("bytes").is_none());
        }
        let e = Excess::Bytes(MAX_EXPORT_BYTES + 1).refusal();
        assert!(e.to_string().contains("bytes"));
    }

    #[test]
    fn a_prepared_file_of_tiny_values_is_refused_before_it_is_built() {
        let head = r#"{"format":"atlas-export","version":4,"data":{"plan":["#;
        let zeros = "0,".repeat(MAX_EXPORT_VALUES);
        let objects = "{},".repeat(MAX_EXPORT_OBJECTS);
        for body in [zeros, objects] {
            // Not even a whole export: nothing after the count is reached.
            let text = format!("{head}{body}0]}}}}");
            assert_eq!(
                parse_export(&text).unwrap_err(),
                bad("the file holds more values than any backup")
            );
        }
    }
}
