//! What a topic keeps on this device beside its conversation (migrations 12 and 13): the open
//! check, a typed answer, the points of the last check, the summary of older turns. The page owns the form of the first two and
//! must take any value for a damaged one. Never synced, never exported, gone with the topic.

use atlas_core::model::UtcMillis;
use rusqlite::{OptionalExtension, params};
use serde::Deserialize;
use serde_json::Value;

use crate::threads::require_thread;
use crate::{Store, StoreError, model};

/// Largest value, as JSON bytes.
pub const MAX_ASIDE_BYTES: usize = 256 * 1024;

/// What can be kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AsideKey {
    /// The open check.
    Check,
    /// The answer typed into the topic's own task.
    Answer,
    /// The points of the last check with what became of each.
    Points,
    /// The summary of the older turns. The host's own: no page may name it.
    #[serde(skip)]
    Recap,
}

impl AsideKey {
    fn as_str(self) -> &'static str {
        match self {
            AsideKey::Check => "check",
            AsideKey::Answer => "answer",
            AsideKey::Points => "points",
            AsideKey::Recap => "recap",
        }
    }
}

impl Store {
    /// What the topic keeps under `key`.
    pub fn thread_aside_get(
        &mut self,
        thread: &str,
        key: AsideKey,
    ) -> Result<Option<Value>, StoreError> {
        model::id("thread_id", thread)?;
        self.read(|c| {
            let text: Option<String> = c
                .query_row(
                    "SELECT value_json FROM thread_aside WHERE thread_id=?1 AND key=?2",
                    [thread, key.as_str()],
                    |r| r.get(0),
                )
                .optional()?;
            Ok(text.and_then(|t| serde_json::from_str(&t).ok()))
        })
    }

    /// Keeps a value, or forgets it with none. This is no activity in the topic.
    pub fn thread_aside_put(
        &mut self,
        thread: &str,
        key: AsideKey,
        value: Option<&Value>,
        now: UtcMillis,
    ) -> Result<(), StoreError> {
        model::id("thread_id", thread)?;
        let text = value.map(Value::to_string);
        if let Some(t) = &text {
            atlas_core::limits::check_json_limits(t, MAX_ASIDE_BYTES, 24).map_err(|_| {
                StoreError::Invalid {
                    field: "value",
                    reason: "is too large or too deep",
                }
            })?;
        }
        self.write(now, |w| {
            // No part of a backup: a preview of one stays valid.
            w.quiet();
            require_thread(w, thread)?;
            match &text {
                Some(t) => w.execute(
                    "INSERT INTO thread_aside(thread_id, key, value_json, updated_utc) VALUES(?1,?2,?3,?4)
                     ON CONFLICT(thread_id, key) DO UPDATE SET value_json=excluded.value_json,
                       updated_utc=excluded.updated_utc",
                    params![thread, key.as_str(), t, now.0],
                )?,
                None => w.execute(
                    "DELETE FROM thread_aside WHERE thread_id=?1 AND key=?2",
                    [thread, key.as_str()],
                )?,
            };
            Ok(())
        })
    }
}
