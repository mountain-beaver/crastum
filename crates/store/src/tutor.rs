//! Stage 05ui: what the tutor keeps on disk (migration 5). Settings (provider profiles,
//! slots, the keyring opt-in flag, instruction overrides) as JSON values by key; the cost
//! meter (one row per model request, never payload text); generated packs with their host
//! record, written together with the pack body. Credentials are never stored here: the
//! host keeps keys in memory or, after a separate consent, in the OS keyring.
//!
//! This module does not depend on `atlas-tutor`: records and meter values are JSON the
//! host serializes; the store checks their size and the fields it relies on.

use std::collections::BTreeMap;
use std::sync::Arc;

use atlas_core::assessment::AssessmentRun;
use atlas_core::limits::check_json_limits;
use atlas_core::model::UtcMillis;
use atlas_core::pack::{Pack, PackSummary};
use atlas_core::session::Session;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::Value;

use crate::learning::{load_pack, load_run, load_session, put_pack};
use crate::model;
use crate::threads::require_thread;
use crate::{RESERVED_PACK_PREFIX, Store, StoreError};

/// Largest settings value (all instruction overrides together fit).
pub const MAX_SETTING_BYTES: usize = 256 * 1024;
/// Deepest settings value.
pub const MAX_SETTING_DEPTH: usize = 8;
/// Largest generated record.
pub const MAX_RECORD_BYTES: usize = 16 * 1024;
/// Largest usage or cost value of a meter row.
pub const MAX_METER_JSON_BYTES: usize = 2048;
/// Most meter rows [`Store::meter_recent`] returns.
pub const MAX_METER_LIST: u32 = 500;

/// A meter row to insert: the `atlas-tutor` `MeterRecord` fields plus the reason code.
#[derive(Debug, Clone, PartialEq)]
pub struct NewMeterRecord {
    /// Request ID (repairs carry `.rN`).
    pub request_id: String,
    /// Skill wire name.
    pub skill: String,
    /// Provider kind wire name.
    pub provider: String,
    /// Model name (may be empty: the CLI's default).
    pub model: String,
    /// Outcome kind (`valid`, `invalid`, `refused`, `cancelled`, `timed_out`, `failed`).
    pub outcome: String,
    /// Reason code (`valid` or the failure code).
    pub code: String,
    /// Duration in milliseconds.
    pub duration_ms: u64,
    /// `Usage` as JSON (token counts only).
    pub usage: Value,
    /// `Cost` as JSON (`kind`, `usd`, ...).
    pub cost: Value,
}

/// A stored meter row.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MeterRow {
    /// Request ID.
    pub request_id: String,
    /// Skill.
    pub skill: String,
    /// Provider kind.
    pub provider: String,
    /// Model.
    pub model: String,
    /// Outcome kind.
    pub outcome: String,
    /// Reason code.
    pub code: String,
    /// Duration in milliseconds.
    pub duration_ms: u64,
    /// Token usage.
    pub usage: Value,
    /// Cost.
    pub cost: Value,
    /// When the row was written (UTC ms).
    pub created_utc: i64,
}

/// Totals over meter rows (the same shape as `atlas_tutor::meter::Totals`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct MeterTotals {
    /// Requests.
    pub requests: u64,
    /// Prompt tokens, cache reads and writes included.
    pub input_tokens: u64,
    /// Output tokens.
    pub output_tokens: u64,
    /// Sum of the estimated costs.
    pub estimated_usd: f64,
    /// Requests whose cost is unknown (shown next to the sum, never counted as zero).
    pub unknown_cost_requests: u64,
}

/// A stored generated pack: the record and the pack's key-free summary.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GeneratedRow {
    /// Pack ID.
    pub pack_id: String,
    /// Revision.
    pub rev: u32,
    /// Digest of the stored pack body.
    pub digest: String,
    /// The host record as stored (`GeneratedRecord` JSON).
    pub record: Value,
    /// When it was saved (UTC ms).
    pub saved_utc: i64,
    /// Last change of the record (UTC ms).
    pub updated_utc: i64,
    /// Key-free pack summary.
    pub summary: PackSummary,
}

fn setting_key(key: &str) -> Result<(), StoreError> {
    if key.is_empty()
        || key.len() > 64
        || !key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'.')
    {
        return Err(StoreError::Invalid {
            field: "setting",
            reason: "keys are 1-64 characters of a-z 0-9 _ .",
        });
    }
    Ok(())
}

fn bounded_json(
    field: &'static str,
    v: &Value,
    max: usize,
    depth: usize,
) -> Result<String, StoreError> {
    let s = serde_json::to_string(v).map_err(|_| StoreError::Invalid {
        field,
        reason: "is not serializable",
    })?;
    check_json_limits(&s, max, depth).map_err(|_| StoreError::Invalid {
        field,
        reason: "is too large or too deeply nested",
    })?;
    Ok(s)
}

/// A token count of a stored usage object: absent, null, negative or not a number counts 0;
/// a count beyond `u64` saturates.
fn token_count(usage: &Value, key: &str) -> u64 {
    let Some(v) = usage.get(key) else { return 0 };
    v.as_u64().unwrap_or_else(|| match v.as_f64() {
        // `as` saturates: a float above u64::MAX becomes u64::MAX.
        Some(f) if f > 0.0 => f as u64,
        _ => 0,
    })
}

fn json_of(s: &str) -> Result<Value, StoreError> {
    serde_json::from_str(s).map_err(|_| StoreError::Corrupt {
        detail: "a stored tutor value is not JSON",
    })
}

/// The record must name exactly this pack: ID, revision and digest.
pub(crate) fn check_record(pack: &Pack, record: &str) -> Result<Value, StoreError> {
    let v: Value = serde_json::from_str(record).map_err(|_| StoreError::Invalid {
        field: "record",
        reason: "is not a JSON object",
    })?;
    bounded_json("record", &v, MAX_RECORD_BYTES, MAX_SETTING_DEPTH)?;
    let same = v.get("pack_id").and_then(Value::as_str) == Some(pack.id().as_str())
        && v.get("rev").and_then(Value::as_u64) == Some(u64::from(pack.rev().0))
        && v.get("digest").and_then(Value::as_str) == Some(pack.digest());
    if !v.is_object() || !same {
        return Err(StoreError::Invalid {
            field: "record",
            reason: "does not name this pack's identifier, revision and digest",
        });
    }
    Ok(v)
}

fn generated_row(c: &Connection, pack_id: &str, rev: u32) -> Result<GeneratedRow, StoreError> {
    let (digest, record, saved_utc, updated_utc): (String, String, i64, i64) = c
        .query_row(
            "SELECT digest, record_json, saved_utc, updated_utc FROM generated_pack WHERE pack_id=?1 AND rev=?2",
            params![pack_id, rev],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?
        .ok_or(StoreError::NotFound {
            what: "generated pack",
        })?;
    let pack = load_pack(c, pack_id, rev)?;
    if pack.digest() != digest {
        return Err(StoreError::Corrupt {
            detail: "a generated record does not match its pack",
        });
    }
    let record = json_of(&record)?;
    if record.get("digest").and_then(Value::as_str) != Some(digest.as_str()) {
        return Err(StoreError::Corrupt {
            detail: "a generated record does not match its pack",
        });
    }
    Ok(GeneratedRow {
        pack_id: pack_id.to_owned(),
        rev,
        digest,
        record,
        saved_utc,
        updated_utc,
        summary: pack.summary(),
    })
}

fn latest_rev(c: &Connection, pack_id: &str) -> Result<u32, StoreError> {
    c.query_row(
        "SELECT max(rev) FROM generated_pack WHERE pack_id=?1",
        [pack_id],
        |r| r.get::<_, Option<u32>>(0),
    )?
    .ok_or(StoreError::NotFound {
        what: "generated pack",
    })
}

fn meter_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<(MeterRow, String, String)> {
    Ok((
        MeterRow {
            request_id: r.get(0)?,
            skill: r.get(1)?,
            provider: r.get(2)?,
            model: r.get(3)?,
            outcome: r.get(4)?,
            code: r.get(5)?,
            duration_ms: r.get::<_, i64>(6)?.max(0) as u64,
            usage: Value::Null,
            cost: Value::Null,
            created_utc: r.get(9)?,
        },
        r.get(7)?,
        r.get(8)?,
    ))
}

impl Store {
    /// Every tutor setting by key.
    pub fn tutor_settings(&mut self) -> Result<BTreeMap<String, Value>, StoreError> {
        self.read(|c| {
            let mut stmt = c.prepare("SELECT key, value_json FROM tutor_setting ORDER BY key")?;
            let rows = stmt
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
                .collect::<Result<Vec<_>, _>>()?;
            rows.into_iter()
                .map(|(k, v)| Ok((k, json_of(&v)?)))
                .collect()
        })
    }

    /// Sets one tutor setting (replacing the stored value).
    pub fn tutor_setting_set(
        &mut self,
        key: &str,
        value: &Value,
        now: UtcMillis,
    ) -> Result<(), StoreError> {
        setting_key(key)?;
        let text = bounded_json("setting", value, MAX_SETTING_BYTES, MAX_SETTING_DEPTH)?;
        self.write(now, |w| {
            w.execute(
                "INSERT INTO tutor_setting(key, value_json, updated_utc) VALUES(?1,?2,?3)
                 ON CONFLICT(key) DO UPDATE SET value_json=excluded.value_json, updated_utc=excluded.updated_utc",
                params![key, text, now.0],
            )?;
            Ok(())
        })
    }

    /// Sets several tutor settings in one transaction: all of them or none.
    pub fn tutor_settings_set(
        &mut self,
        entries: &[(&str, Value)],
        now: UtcMillis,
    ) -> Result<(), StoreError> {
        let mut texts = Vec::with_capacity(entries.len());
        for (key, value) in entries {
            setting_key(key)?;
            let text = bounded_json("setting", value, MAX_SETTING_BYTES, MAX_SETTING_DEPTH)?;
            texts.push((*key, text));
        }
        self.write(now, |w| {
            for (key, text) in &texts {
                w.execute(
                    "INSERT INTO tutor_setting(key, value_json, updated_utc) VALUES(?1,?2,?3)
                     ON CONFLICT(key) DO UPDATE SET value_json=excluded.value_json, updated_utc=excluded.updated_utc",
                    params![key, text, now.0],
                )?;
            }
            Ok(())
        })
    }

    /// Appends a meter row.
    pub fn meter_insert(&mut self, r: &NewMeterRecord, now: UtcMillis) -> Result<(), StoreError> {
        model::id("request_id", &r.request_id)?;
        for (field, v, max) in [
            ("skill", &r.skill, 32usize),
            ("provider", &r.provider, 32),
            ("outcome", &r.outcome, 32),
            ("code", &r.code, 64),
        ] {
            model::label(field, v, max)?;
        }
        if r.model.chars().count() > 128 || r.model.chars().any(char::is_control) {
            return Err(StoreError::Invalid {
                field: "model",
                reason: "is too long or has control characters",
            });
        }
        let usage = bounded_json("usage", &r.usage, MAX_METER_JSON_BYTES, 3)?;
        let cost = bounded_json("cost", &r.cost, MAX_METER_JSON_BYTES, 3)?;
        let duration = i64::try_from(r.duration_ms).unwrap_or(i64::MAX);
        self.write(now, |w| {
            w.execute(
                "INSERT INTO meter_record(request_id, skill, provider, model, outcome, code, duration_ms, usage_json, cost_json, created_utc)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
                params![
                    r.request_id,
                    r.skill,
                    r.provider,
                    r.model,
                    r.outcome,
                    r.code,
                    duration,
                    usage,
                    cost,
                    now.0
                ],
            )?;
            Ok(())
        })
    }

    /// The newest `limit` meter rows, newest first (at most [`MAX_METER_LIST`]).
    pub fn meter_recent(&mut self, limit: u32) -> Result<Vec<MeterRow>, StoreError> {
        let limit = limit.min(MAX_METER_LIST);
        self.read(|c| {
            let mut stmt = c.prepare(
                "SELECT request_id, skill, provider, model, outcome, code, duration_ms, usage_json, cost_json, created_utc
                 FROM meter_record ORDER BY seq DESC LIMIT ?1",
            )?;
            let rows = stmt
                .query_map([limit], meter_row)?
                .collect::<Result<Vec<_>, _>>()?;
            rows.into_iter()
                .map(|(mut m, usage, cost)| {
                    m.usage = json_of(&usage)?;
                    m.cost = json_of(&cost)?;
                    Ok(m)
                })
                .collect()
        })
    }

    /// Totals over every meter row.
    pub fn meter_totals(&mut self) -> Result<MeterTotals, StoreError> {
        // Summed here with saturating adds (as `atlas_tutor::meter::Meter::totals`), not in
        // SQL: SQLite's integer sum overflows on huge counts and then fails every later call,
        // and a count above i64::MAX is a REAL there.
        self.read(|c| {
            let mut stmt = c.prepare("SELECT usage_json, cost_json FROM meter_record")?;
            let rows =
                stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
            let mut t = MeterTotals::default();
            for row in rows {
                let (usage, cost) = row?;
                let usage = json_of(&usage).unwrap_or(Value::Null);
                let cost = json_of(&cost).unwrap_or(Value::Null);
                t.requests = t.requests.saturating_add(1);
                for key in ["input_tokens", "cache_read_tokens", "cache_write_tokens"] {
                    t.input_tokens = t.input_tokens.saturating_add(token_count(&usage, key));
                }
                t.output_tokens = t
                    .output_tokens
                    .saturating_add(token_count(&usage, "output_tokens"));
                match cost.get("kind").and_then(Value::as_str) {
                    Some("estimated") => {
                        let usd = cost.get("usd").and_then(Value::as_f64).unwrap_or(0.0);
                        if usd.is_finite() {
                            t.estimated_usd += usd;
                        }
                    }
                    Some("unknown") => {
                        t.unknown_cost_requests = t.unknown_cost_requests.saturating_add(1);
                    }
                    _ => {}
                }
            }
            Ok(t)
        })
    }

    /// Saves a generated pack: the pack body and its record in one transaction. The record
    /// must name exactly this pack (ID, revision, digest); a built-in identifier is
    /// refused. Saving the same pack again returns the stored row unchanged (a cleared
    /// record is never reset); another body under the same identifier is a conflict.
    pub fn generated_save(
        &mut self,
        pack: &Pack,
        record_json: &str,
        now: UtcMillis,
    ) -> Result<GeneratedRow, StoreError> {
        self.generated_put(pack, record_json, None, now)
    }

    /// Saves the tasks of "Check understanding" like [`Store::generated_save`] and notes the
    /// topic they belong to: deleting it takes along the ones without a review card.
    pub fn practice_save(
        &mut self,
        pack: &Pack,
        record_json: &str,
        thread: &str,
        now: UtcMillis,
    ) -> Result<GeneratedRow, StoreError> {
        model::id("thread_id", thread)?;
        self.generated_put(pack, record_json, Some(thread), now)
    }

    /// The questions of a topic's earlier checks, the newest check first, at most `limit`: the
    /// prompt of every task, without answers. A pack that cannot be read is passed over.
    pub fn practice_questions(
        &mut self,
        thread: &str,
        limit: usize,
    ) -> Result<Vec<String>, StoreError> {
        model::id("thread_id", thread)?;
        self.read(|c| {
            let mut stmt = c.prepare(
                "SELECT p.pack_id, p.rev FROM practice_pack p
                 JOIN generated_pack g ON g.pack_id=p.pack_id AND g.rev=p.rev
                 WHERE p.thread_id=?1 ORDER BY g.saved_utc DESC, p.pack_id LIMIT ?2",
            )?;
            let limit_rows = i64::try_from(limit).unwrap_or(i64::MAX);
            let packs = stmt
                .query_map(params![thread, limit_rows], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?))
                })?
                .collect::<Result<Vec<_>, _>>()?;
            let mut out = Vec::new();
            for (id, rev) in packs {
                let Ok(pack) = load_pack(c, &id, rev) else {
                    continue;
                };
                out.extend(pack.tasks().iter().map(|t| t.prompt.clone()));
                if out.len() >= limit {
                    break;
                }
            }
            out.truncate(limit);
            Ok(out)
        })
    }

    fn generated_put(
        &mut self,
        pack: &Pack,
        record_json: &str,
        thread: Option<&str>,
        now: UtcMillis,
    ) -> Result<GeneratedRow, StoreError> {
        if pack.id().as_str().starts_with(RESERVED_PACK_PREFIX) {
            return Err(StoreError::Invalid {
                field: "pack",
                reason: "a generated pack may not use the built-in namespace",
            });
        }
        let record = check_record(pack, record_json)?;
        let record = serde_json::to_string(&record).map_err(|_| StoreError::Invalid {
            field: "record",
            reason: "is not serializable",
        })?;
        let (id, rev) = (pack.id().as_str(), pack.rev().0);
        self.write(now, |w| {
            if let Some(t) = thread {
                require_thread(w, t)?;
            }
            let stored: Option<String> = w
                .query_row(
                    "SELECT digest FROM generated_pack WHERE pack_id=?1 AND rev=?2",
                    params![id, rev],
                    |r| r.get(0),
                )
                .optional()?;
            match stored {
                Some(d) if d == pack.digest() => {
                    w.unchanged();
                    return generated_row(w, id, rev);
                }
                Some(_) => {
                    return Err(StoreError::Conflict {
                        detail: "another generated pack has this identifier and revision",
                    });
                }
                None => {}
            }
            put_pack(w, pack)?;
            w.execute(
                "INSERT INTO generated_pack(pack_id, rev, digest, record_json, saved_utc, updated_utc) VALUES(?1,?2,?3,?4,?5,?5)",
                params![id, rev, pack.digest(), record, now.0],
            )?;
            if let Some(t) = thread {
                w.execute(
                    "INSERT INTO practice_pack(pack_id, rev, thread_id) VALUES(?1,?2,?3)",
                    params![id, rev, t],
                )?;
            }
            generated_row(w, id, rev)
        })
    }

    /// Every generated pack, newest first.
    pub fn generated_list(&mut self) -> Result<Vec<GeneratedRow>, StoreError> {
        self.read(|c| {
            let mut stmt = c.prepare(
                "SELECT pack_id, rev FROM generated_pack ORDER BY saved_utc DESC, pack_id",
            )?;
            let keys = stmt
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, u32>(1)?)))?
                .collect::<Result<Vec<_>, _>>()?;
            keys.iter()
                .map(|(id, rev)| generated_row(c, id, *rev))
                .collect()
        })
    }

    /// The latest revision of a generated pack with its record.
    pub fn generated_get(&mut self, pack_id: &str) -> Result<(Pack, GeneratedRow), StoreError> {
        model::id("pack_id", pack_id)?;
        self.read(|c| {
            let rev = latest_rev(c, pack_id)?;
            let row = generated_row(c, pack_id, rev)?;
            Ok((Arc::unwrap_or_clone(load_pack(c, pack_id, rev)?), row))
        })
    }

    /// Replaces the record of a stored generated pack (for example after placement cleared
    /// the flag). The new record must name the same pack and digest.
    pub fn generated_update(
        &mut self,
        pack_id: &str,
        rev: u32,
        record_json: &str,
        now: UtcMillis,
    ) -> Result<GeneratedRow, StoreError> {
        model::id("pack_id", pack_id)?;
        self.write(now, |w| {
            generated_row(w, pack_id, rev)?;
            let pack = load_pack(w, pack_id, rev)?;
            let record = check_record(&pack, record_json)?;
            let record = serde_json::to_string(&record).map_err(|_| StoreError::Invalid {
                field: "record",
                reason: "is not serializable",
            })?;
            w.execute(
                "UPDATE generated_pack SET record_json=?3, updated_utc=?4 WHERE pack_id=?1 AND rev=?2",
                params![pack_id, rev, record, now.0],
            )?;
            generated_row(w, pack_id, rev)
        })
    }

    /// A session as the core holds it and its exact pack (the tutor builds its context from
    /// these, never from text the page sends). Re-validated like every load.
    pub fn session_with_pack(&mut self, session_id: &str) -> Result<(Session, Pack), StoreError> {
        model::id("session_id", session_id)?;
        self.read(|c| {
            let l = load_session(c, session_id)?;
            Ok((l.session, Arc::unwrap_or_clone(l.pack)))
        })
    }

    /// An assessment run as the core holds it, with its pack identity.
    pub fn assessment_run(
        &mut self,
        run_id: &str,
    ) -> Result<(AssessmentRun, Option<(String, u32)>), StoreError> {
        model::id("run_id", run_id)?;
        self.read(|c| {
            let l = load_run(c, run_id)?;
            Ok((l.run, l.pack))
        })
    }

    /// A stored pack by identifier and revision (digest re-checked).
    pub fn pack_get(&mut self, pack_id: &str, rev: u32) -> Result<Pack, StoreError> {
        model::id("pack_id", pack_id)?;
        self.read(|c| load_pack(c, pack_id, rev).map(Arc::unwrap_or_clone))
    }
}
