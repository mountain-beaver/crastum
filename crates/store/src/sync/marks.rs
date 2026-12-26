//! Withdrawn tasks in the journal (docs/sync.md): `task` (`pack/task`) has one register,
//! `mark` (`{withdrawn, reason}`), the last writer wins. An app that does not know the kind
//! keeps it and passes it on, and goes on asking the task.

use rusqlite::{Connection, TransactionBehavior};
use serde_json::{Value, json};

use super::journal::{Origin, clear_marks, set_if_new};
use super::*;
use crate::marks::{TaskMark, mark_row, reason_ok, write_mark};

/// Set by migration 12: marks that came before this build knew them wait for their rows.
const UNSETTLED: &str = "marks_unsettled";
const MARK: &str = "mark";
/// Largest value of a register, as JSON bytes.
const MAX_VALUE_BYTES: usize = 4 * 1024;

/// Whether a value may enter its register. Only the form is checked: what a later build
/// writes differently is kept and not shown.
pub(super) fn field_ok(id: &str, v: &Value) -> bool {
    atlas_core::withdrawn::skill_parts(id).is_some()
        && atlas_core::limits::check_json_limits(&v.to_string(), MAX_VALUE_BYTES, 8).is_ok()
}

pub(super) fn record_task(
    c: &Connection,
    skill: &str,
    origin: Origin,
    now: UtcMillis,
) -> Result<(), StoreError> {
    // A row goes only with everything else (a backup that replaces it).
    let Some(m) = mark_row(c, skill)? else {
        return Ok(());
    };
    let value = json!({"withdrawn": m.withdrawn, "reason": m.reason});
    let key = ("task", skill, MARK);
    set_if_new(c, key, value, origin, m.updated_utc, now)?;
    Ok(())
}

/// Writes the mark of a task from its register. One this build cannot read changes nothing.
pub(super) fn settle_task(c: &Connection, skill: &str) -> Result<(), StoreError> {
    let Some((hlc, v)) = field_get(c, "task", skill, MARK)? else {
        return Ok(());
    };
    let Some(withdrawn) = v["withdrawn"].as_bool() else {
        return Ok(());
    };
    let reason = v["reason"].as_str().filter(|r| reason_ok(r));
    let reason = reason.unwrap_or_default().to_owned();
    let before = mark_row(c, skill)?;
    // The time too: two devices that said the same must hold the same row.
    let as_sent =
        |b: TaskMark| b.withdrawn == withdrawn && b.reason == reason && b.updated_utc == hlc.ms();
    if before.is_some_and(as_sent) {
        return Ok(());
    }
    write_mark(
        c,
        &TaskMark {
            skill: skill.to_owned(),
            withdrawn,
            reason,
            updated_utc: hlc.ms(),
        },
    )
}

/// Shows what other devices sent while this one ran a build that only kept it. Runs once,
/// when the store is opened after migration 12.
pub(crate) fn settle_after_update(conn: &mut Connection) -> Result<(), StoreError> {
    if meta(conn, UNSETTLED)?.is_none() {
        return Ok(());
    }
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let sql = "SELECT DISTINCT id FROM sync_field WHERE kind='task'";
    for skill in ids(&tx, sql, [])? {
        // An earlier build did not check what it kept.
        if atlas_core::withdrawn::skill_parts(&skill).is_some() {
            settle_task(&tx, &skill)?;
        }
    }
    tx.execute("DELETE FROM sync_meta WHERE key=?1", [UNSETTLED])?;
    clear_marks(&tx)?;
    tx.commit()?;
    Ok(())
}
