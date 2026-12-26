//! Working state of screens that keep it themselves (stage MVP, D-98): the Studio's thread,
//! notes and preferences and the sessions of its draft lesson, as named texts. The store
//! checks the shape of a key and the size of a value; it does not read the value (the
//! screen that wrote it validates it on load). Migration 6, export version 3.

use std::collections::BTreeMap;

use atlas_core::model::UtcMillis;
use rusqlite::{Connection, params};

use crate::{Store, StoreError};

/// Whether this computer looks for new versions (`off`). It belongs to the computer: a
/// restored backup must not switch the network request on again.
pub const UPDATES_KEY: &str = "atlas.updates.check";

/// Longest key, in bytes.
pub const MAX_KEY_BYTES: usize = 96;
/// Largest value, in bytes.
pub const MAX_VALUE_BYTES: usize = 4 * 1024 * 1024;
/// Most keys stored.
pub const MAX_KEYS: usize = 64;

/// A key: 1 to [`MAX_KEY_BYTES`] of `a-z`, `0-9`, `.`, `-`, `_`, starting with `atlas.`.
pub fn check_key(key: &str) -> Result<(), StoreError> {
    let ok = key.len() <= MAX_KEY_BYTES
        && key.starts_with("atlas.")
        && key.len() > "atlas.".len()
        && key.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'_')
        });
    if ok {
        Ok(())
    } else {
        Err(StoreError::Invalid {
            field: "ui_state.key",
            reason: "is not a valid key",
        })
    }
}

fn check_value(value: &str) -> Result<(), StoreError> {
    if value.len() > MAX_VALUE_BYTES {
        return Err(StoreError::TooLarge {
            bytes: value.len(),
            limit: MAX_VALUE_BYTES,
        });
    }
    Ok(())
}

/// Every stored key with its value.
pub(crate) fn all(c: &Connection) -> Result<BTreeMap<String, String>, StoreError> {
    let mut stmt = c.prepare("SELECT key, value FROM ui_state ORDER BY key")?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
        .collect::<Result<BTreeMap<_, _>, _>>()?;
    Ok(rows)
}

/// Writes (`Some`) or removes (`None`) one key in the caller's transaction.
pub(crate) fn put_in(
    c: &Connection,
    key: &str,
    value: Option<&str>,
    now: UtcMillis,
) -> Result<(), StoreError> {
    check_key(key)?;
    match value {
        None => {
            c.execute("DELETE FROM ui_state WHERE key=?1", params![key])?;
        }
        Some(v) => {
            check_value(v)?;
            let exists: bool = c.query_row(
                "SELECT count(*) FROM ui_state WHERE key=?1",
                params![key],
                |r| r.get::<_, i64>(0),
            )? > 0;
            if !exists {
                let n: i64 = c.query_row("SELECT count(*) FROM ui_state", [], |r| r.get(0))?;
                if n as usize >= MAX_KEYS {
                    return Err(StoreError::Invalid {
                        field: "ui_state",
                        reason: "holds at most 64 keys",
                    });
                }
            }
            c.execute(
                "INSERT INTO ui_state(key, value, updated_utc) VALUES(?1,?2,?3)
                 ON CONFLICT(key) DO UPDATE SET value=excluded.value, updated_utc=excluded.updated_utc",
                params![key, v, now.0],
            )?;
        }
    }
    Ok(())
}

impl Store {
    /// Every key of the screens' working state with its value.
    pub fn ui_state_all(&mut self) -> Result<BTreeMap<String, String>, StoreError> {
        self.read(all)
    }

    /// Writes one key (`Some`) or removes it (`None`), in its own transaction.
    pub fn ui_state_put(
        &mut self,
        key: &str,
        value: Option<&str>,
        now: UtcMillis,
    ) -> Result<(), StoreError> {
        check_key(key)?;
        if let Some(v) = value {
            check_value(v)?;
        }
        self.write(now, |w| put_in(w, key, value, now))
    }
}
