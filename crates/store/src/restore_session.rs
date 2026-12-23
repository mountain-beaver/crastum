//! A session of a backup with its answers.

use atlas_core::session::Session;
use rusqlite::{Connection, params};

use crate::export::ExportSession;
use crate::{StoreError, Tx, learning};

fn bad(detail: &'static str) -> StoreError {
    StoreError::NotBackup { detail }
}

/// Inserts a session and its answers, validated through the core and the schema.
pub(crate) fn insert(w: &Tx<'_>, s: &ExportSession) -> Result<(), StoreError> {
    // The core re-validates the snapshot; then it must belong to its exact pack.
    let session: Session = serde_json::from_value(s.snapshot.clone())
        .map_err(|_| bad("a session snapshot fails validation"))?;
    let pack = learning::load_pack(w, session.pack().id.as_str(), session.pack().rev.0)
        .map_err(|_| bad("a session refers to a missing pack"))?;
    session
        .verify_against(&pack)
        .map_err(|_| bad("a session does not match its pack"))?;
    learning::insert_session(w, &s.thread_id, &session, s.started_utc)?;
    for i in 0..session.attempts().len() {
        if !shared_attempt(w, &session, i)? {
            learning::record_attempt(w, &session, i, false, |_| Ok(()))?;
        }
    }
    Ok(())
}

/// Whether another session already brought this very answer: work continued on two devices
/// from one backup gives two sessions with the same first answers, which have one row.
fn shared_attempt(c: &Connection, s: &Session, index: usize) -> Result<bool, StoreError> {
    let a = &s.attempts()[index];
    let answer = serde_json::to_string(&a.answer).map_err(|_| StoreError::WriteFailed)?;
    let same: i64 = c.query_row(
        "SELECT count(*) FROM attempt t JOIN submission u ON u.attempt_id=t.id
         WHERE t.id=?1 AND u.client_event=?2 AND u.session_id<>?3 AND t.pack_id=?4 AND t.rev=?5
           AND t.task=?6 AND t.state_json=?7 AND t.correct=?8 AND t.hints=?9 AND t.submitted_utc=?10",
        params![
            a.id.as_str(),
            a.client_event.as_str(),
            s.id().as_str(),
            s.pack().id.as_str(),
            s.pack().rev.0,
            s.task_id().as_str(),
            answer,
            i64::from(a.correct),
            i64::from(a.hints),
            a.submitted_utc.0
        ],
        |r| r.get(0),
    )?;
    Ok(same > 0)
}
