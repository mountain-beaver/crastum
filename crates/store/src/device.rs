//! What belongs to this computer and not to the learner's data: a restored backup does not
//! change it, and it never leaves in a backup or through the sync.
//!
//! The interface language is one of these when older builds do not know it. They read `auto`,
//! `en` and `ru` in the setting `locale` and take any other value for damaged data, but they
//! pass over a setting whose name they do not know. So a newer language stands in a setting of
//! its own, and `locale` is absent meanwhile: an older build follows the system. A `locale`
//! that is there again was chosen later, in an older build, and counts more.

use atlas_core::model::UtcMillis;
use rusqlite::{Connection, OptionalExtension, params};

use crate::StoreError;
use crate::model::Locale;
use crate::ui_state::{self, UPDATES_KEY};

/// The setting with an interface language that older builds do not know.
pub(crate) const LANGUAGE: &str = "interface_language";

/// The language only this computer knows about, unless `locale` says something else. A value
/// of a newer build reads as none.
pub(crate) fn language(c: &Connection) -> Result<Option<Locale>, StoreError> {
    let value: Option<String> = c
        .query_row(
            "SELECT value_json FROM setting
             WHERE name=?1 AND NOT EXISTS(SELECT 1 FROM setting WHERE name='locale')",
            [LANGUAGE],
            |r| r.get(0),
        )
        .optional()?;
    Ok(value
        .and_then(|v| serde_json::from_str::<Locale>(&v).ok())
        .filter(|l| l.only_here()))
}

/// Stores the choice of a language. At most one of the two settings is left.
pub(crate) fn choose_language(c: &Connection, l: Locale) -> Result<(), StoreError> {
    let (name, other) = if l.only_here() {
        (LANGUAGE, "locale")
    } else {
        ("locale", LANGUAGE)
    };
    let value = serde_json::to_string(&l).map_err(|_| StoreError::WriteFailed)?;
    c.execute("DELETE FROM setting WHERE name=?1", [other])?;
    c.execute(
        "INSERT INTO setting(name, value_json) VALUES(?1,?2)
         ON CONFLICT(name) DO UPDATE SET value_json=excluded.value_json",
        params![name, value],
    )?;
    Ok(())
}

/// The choices a backup that replaces everything leaves as they are.
pub(crate) struct Kept {
    updates: Option<String>,
    language: Option<Locale>,
}

impl Kept {
    /// Reads them before the data is cleared.
    pub(crate) fn take(c: &Connection) -> Result<Kept, StoreError> {
        Ok(Kept {
            updates: ui_state::all(c)?.remove(UPDATES_KEY),
            language: language(c)?,
        })
    }

    /// Writes them over the restored data. A language the backup names is the learner's
    /// choice for everything it replaces.
    pub(crate) fn put_back(self, c: &Connection, named: Option<Locale>) -> Result<(), StoreError> {
        if let Some(v) = &self.updates {
            ui_state::put_in(c, UPDATES_KEY, Some(v), UtcMillis(0))?;
        }
        match self.language {
            Some(l) if named.is_none() => choose_language(c, l),
            _ => Ok(()),
        }
    }
}
