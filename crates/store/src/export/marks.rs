//! Withdrawn tasks in a backup (`task_marks`, version 7).

use std::collections::BTreeSet;

use rusqlite::Connection;

use super::{ExportData, bad};
use crate::StoreError;
use crate::marks::write_mark;

/// Writes the marks of the skills in `only` (none: all).
pub(super) fn insert(
    w: &Connection,
    data: &ExportData,
    only: Option<&BTreeSet<String>>,
) -> Result<(), StoreError> {
    let mut seen = BTreeSet::new();
    for m in &data.task_marks {
        if !m.ok() || !seen.insert(&m.skill) {
            return Err(bad("a mark of a task fails validation"));
        }
        if only.is_none_or(|s| s.contains(&m.skill)) {
            write_mark(w, m)?;
        }
    }
    Ok(())
}

/// The skills only the backup says something about: what the learner said here stays.
pub(super) fn missing(here: &ExportData, there: &ExportData) -> BTreeSet<String> {
    let known: BTreeSet<&str> = here.task_marks.iter().map(|m| m.skill.as_str()).collect();
    let theirs = there.task_marks.iter().map(|m| &m.skill);
    theirs
        .filter(|s| !known.contains(s.as_str()))
        .cloned()
        .collect()
}
