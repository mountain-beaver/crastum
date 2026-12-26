//! Typed store errors. Every message is safe to log and to show: no paths, no learner text,
//! no SQL. `code()` is stable and is what the desktop host sends to the view.

use atlas_core::assessment::AssessmentError;
use atlas_core::pack::PackError;
use atlas_core::plan::PlanError;
use atlas_core::session::SessionError;
use rusqlite::ErrorCode;
use serde::Serialize;
use thiserror::Error;

/// Why a store operation failed. Nothing was written when an error is returned.
#[derive(Debug, Clone, PartialEq, Error, Serialize)]
#[serde(tag = "error", rename_all = "snake_case")]
pub enum StoreError {
    /// The database file was written by a newer Crastum. It is left untouched.
    #[error("the database uses schema {found}; this build supports up to {supported}")]
    NewerSchema {
        /// Schema version found in the file.
        found: u32,
        /// Newest schema this build knows.
        supported: u32,
    },
    /// The backup file was written by a newer Crastum.
    #[error("the backup uses format version {found}; this build reads up to {supported}")]
    NewerBackup {
        /// Format version found in the file.
        found: u32,
        /// Newest format this build reads.
        supported: u32,
    },
    /// The export would be larger than any backup this build can restore.
    #[error("the backup would be {bytes} bytes; the limit is {limit}")]
    TooLarge {
        /// Size of the serialized export.
        bytes: usize,
        /// Largest backup a restore accepts.
        limit: usize,
    },
    /// The export would hold more values or objects than any backup this build restores.
    /// The code is that of [`StoreError::TooLarge`]; the numbers are counts, not bytes.
    #[error("the backup would hold {found} values or objects; the limit is {limit}")]
    TooManyValues {
        /// Values or objects in the serialized export.
        found: usize,
        /// Most of them a restore accepts.
        limit: usize,
    },
    /// The file is not a Crastum backup, or it fails validation.
    #[error("not a valid Crastum backup: {detail}")]
    NotBackup {
        /// What is wrong, without file content.
        detail: &'static str,
    },
    /// An argument is outside its limits.
    #[error("invalid {field}: {reason}")]
    Invalid {
        /// The argument.
        field: &'static str,
        /// The rule it breaks.
        reason: &'static str,
    },
    /// The named object does not exist.
    #[error("{what} not found")]
    NotFound {
        /// Kind of object.
        what: &'static str,
    },
    /// The object exists with other content, or the request no longer applies.
    #[error("conflict: {detail}")]
    Conflict {
        /// What conflicts.
        detail: &'static str,
    },
    /// A newer draft is already stored.
    #[error("a newer version is stored (sequence {current})")]
    Stale {
        /// The stored sequence.
        current: u64,
    },
    /// The disk (or the database size limit) is full.
    #[error("storage is full")]
    StorageFull,
    /// The database file or its folder is read-only.
    #[error("the database is read-only")]
    ReadOnly,
    /// Another process holds the database lock longer than the busy timeout.
    #[error("the database is busy")]
    Busy,
    /// Stored data failed validation on load.
    #[error("stored data failed validation: {detail}")]
    Corrupt {
        /// What failed.
        detail: &'static str,
    },
    /// The write failed for another reason (I/O error). Retrying may help.
    #[error("the write failed")]
    WriteFailed,
    /// The database cannot be opened.
    #[error("the database cannot be opened")]
    Unavailable,
    /// A learning-session rule refused the operation.
    #[error("session: {cause}")]
    Session {
        /// The core error.
        cause: SessionError,
    },
    /// An assessment rule refused the operation.
    #[error("assessment: {cause}")]
    Assessment {
        /// The core error.
        cause: AssessmentError,
    },
    /// A plan rule refused the operation.
    #[error("plan: {cause}")]
    Plan {
        /// The core error.
        cause: PlanError,
    },
    /// A pack failed to parse or validate.
    #[error("pack: {cause}")]
    Pack {
        /// The core error.
        cause: PackError,
    },
}

impl StoreError {
    /// Stable code for the view's message catalog.
    pub fn code(&self) -> &'static str {
        match self {
            StoreError::NewerSchema { .. } | StoreError::NewerBackup { .. } => {
                "unsupported_version"
            }
            StoreError::NotBackup { .. } => "not_backup",
            StoreError::TooLarge { .. } | StoreError::TooManyValues { .. } => "too_large",
            StoreError::Invalid { .. } => "invalid",
            StoreError::NotFound { .. } => "not_found",
            StoreError::Conflict { .. } => "conflict",
            StoreError::Stale { .. } => "stale",
            StoreError::StorageFull => "storage_full",
            StoreError::ReadOnly => "read_only",
            StoreError::Busy => "busy",
            StoreError::Corrupt { .. } => "corrupt",
            StoreError::WriteFailed => "write_failed",
            StoreError::Unavailable => "unavailable",
            StoreError::Session {
                cause: SessionError::Conflict { .. } | SessionError::StaleDraft { .. },
            } => "conflict",
            StoreError::Session { .. } => "session",
            StoreError::Assessment { .. } => "assessment",
            StoreError::Plan {
                cause: PlanError::Conflict { .. },
            } => "conflict",
            StoreError::Plan { .. } => "plan",
            StoreError::Pack { .. } => "pack",
        }
    }

    /// Whether the same request may succeed later without changes.
    pub fn retryable(&self) -> bool {
        matches!(
            self,
            StoreError::StorageFull | StoreError::Busy | StoreError::WriteFailed
        )
    }
}

impl From<rusqlite::Error> for StoreError {
    fn from(e: rusqlite::Error) -> StoreError {
        match &e {
            rusqlite::Error::SqliteFailure(f, _) => match f.code {
                ErrorCode::DiskFull => StoreError::StorageFull,
                ErrorCode::ReadOnly => StoreError::ReadOnly,
                ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked => StoreError::Busy,
                ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt => StoreError::Corrupt {
                    detail: "the database file is damaged",
                },
                ErrorCode::CannotOpen | ErrorCode::PermissionDenied => StoreError::Unavailable,
                ErrorCode::ConstraintViolation => StoreError::Conflict {
                    detail: "a stored record already holds this identity",
                },
                _ => StoreError::WriteFailed,
            },
            rusqlite::Error::QueryReturnedNoRows => StoreError::NotFound { what: "record" },
            rusqlite::Error::FromSqlConversionFailure(..)
            | rusqlite::Error::InvalidColumnType(..)
            | rusqlite::Error::IntegralValueOutOfRange(..) => StoreError::Corrupt {
                detail: "a stored value has the wrong type",
            },
            _ => StoreError::WriteFailed,
        }
    }
}

impl From<SessionError> for StoreError {
    fn from(cause: SessionError) -> StoreError {
        StoreError::Session { cause }
    }
}

impl From<AssessmentError> for StoreError {
    fn from(cause: AssessmentError) -> StoreError {
        StoreError::Assessment { cause }
    }
}

impl From<PlanError> for StoreError {
    fn from(cause: PlanError) -> StoreError {
        StoreError::Plan { cause }
    }
}

impl From<PackError> for StoreError {
    fn from(cause: PackError) -> StoreError {
        StoreError::Pack { cause }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sqlite(code: ErrorCode) -> rusqlite::Error {
        use rusqlite::ffi;
        let raw = match code {
            ErrorCode::DiskFull => ffi::SQLITE_FULL,
            ErrorCode::ReadOnly => ffi::SQLITE_READONLY,
            ErrorCode::DatabaseBusy => ffi::SQLITE_BUSY,
            ErrorCode::CannotOpen => ffi::SQLITE_CANTOPEN,
            ErrorCode::ConstraintViolation => ffi::SQLITE_CONSTRAINT,
            ErrorCode::NotADatabase => ffi::SQLITE_NOTADB,
            _ => ffi::SQLITE_IOERR,
        };
        let e = ffi::Error::new(raw);
        assert_eq!(e.code, code);
        rusqlite::Error::SqliteFailure(e, Some("/home/someone/secret path".to_owned()))
    }

    #[test]
    fn sqlite_failures_map_to_typed_errors() {
        assert_eq!(
            StoreError::from(sqlite(ErrorCode::DiskFull)),
            StoreError::StorageFull
        );
        assert_eq!(
            StoreError::from(sqlite(ErrorCode::ReadOnly)),
            StoreError::ReadOnly
        );
        assert_eq!(
            StoreError::from(sqlite(ErrorCode::DatabaseBusy)),
            StoreError::Busy
        );
        assert_eq!(
            StoreError::from(sqlite(ErrorCode::SystemIoFailure)),
            StoreError::WriteFailed
        );
        assert_eq!(
            StoreError::from(sqlite(ErrorCode::DiskFull)).code(),
            "storage_full"
        );
        assert!(StoreError::from(sqlite(ErrorCode::DiskFull)).retryable());
        assert!(!StoreError::from(sqlite(ErrorCode::ReadOnly)).retryable());
    }

    #[test]
    fn messages_never_carry_paths_or_sql() {
        for code in [
            ErrorCode::DiskFull,
            ErrorCode::ReadOnly,
            ErrorCode::CannotOpen,
            ErrorCode::ConstraintViolation,
            ErrorCode::SystemIoFailure,
            ErrorCode::NotADatabase,
        ] {
            let e = StoreError::from(sqlite(code));
            let text = format!("{e} {}", serde_json::to_string(&e).unwrap());
            assert!(!text.contains("/home"), "{text}");
            assert!(!text.contains("secret"), "{text}");
        }
    }
}
