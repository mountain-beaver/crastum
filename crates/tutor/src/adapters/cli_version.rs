//! Which versions of a program may answer. Crastum switches the tools of Codex off with
//! `-c features...`; a version that does not know `features.view_image` ignores the key without a
//! word and lets the model read any image on the disk (seen in 0.146.0). OpenCode is locked by a
//! configuration whose words changed with 2.0. So an old version is refused, not trusted.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::SystemTime;

use super::cli::CliKind;

/// The oldest version seen to honour every switch (checked against a mock provider; for Codex,
/// the versions between 0.146.0 and this one were not). `None`: any version may answer.
fn oldest(kind: CliKind) -> Option<(u64, u64)> {
    match kind {
        CliKind::Codex => Some((0, 174)),
        CliKind::OpenCode => Some((2, 5)),
        CliKind::Claude | CliKind::Gemini | CliKind::Custom => None,
    }
}

/// Whether the version of this program decides if it may answer.
pub(super) fn matters(kind: CliKind) -> bool {
    oldest(kind).is_some()
}

/// A program file as it was when it was asked. An update writes another file or place.
type Seen = (PathBuf, Option<SystemTime>, u64);

static GOOD: LazyLock<Mutex<HashSet<Seen>>> = LazyLock::new(Mutex::default);

fn seen(program: &str) -> Option<Seen> {
    let path = std::fs::canonicalize(Path::new(program)).ok()?;
    let meta = std::fs::metadata(&path).ok()?;
    Some((path, meta.modified().ok(), meta.len()))
}

/// Whether this very file already gave a good version in this run of the app.
pub(super) fn known_good(program: &str) -> bool {
    let known = GOOD.lock().unwrap_or_else(PoisonError::into_inner);
    seen(program).is_some_and(|s| known.contains(&s))
}

pub(super) fn remember(program: &str) {
    if let Some(s) = seen(program) {
        GOOD.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(s);
    }
}

/// Whether the output of `--version` ("codex-cli 0.177.4", "opencode v2.5.1") names a version
/// that may be used. What cannot be read may not.
pub(super) fn recent(kind: CliKind, stdout: &[u8]) -> bool {
    let Some(oldest) = oldest(kind) else {
        return true;
    };
    let version = named(stdout);
    // The words of OpenCode's configuration changed with a major version before: another one is
    // trusted only after `tests/opencode_lock.rs` has passed on it.
    version.is_some_and(|v| v >= oldest && (kind != CliKind::OpenCode || v.0 == oldest.0))
}

/// Whether the output names a version below the oldest one: only then may another program stand in.
pub(super) fn too_old(kind: CliKind, stdout: &[u8]) -> bool {
    oldest(kind)
        .zip(named(stdout))
        .is_some_and(|(oldest, v)| v < oldest)
}

/// The version named in the output of `--version`.
fn named(stdout: &[u8]) -> Option<(u64, u64)> {
    let text = String::from_utf8_lossy(stdout);
    text.split_whitespace().find_map(|w| {
        let mut parts = w.strip_prefix('v').unwrap_or(w).split('.');
        let major = parts.next()?.parse::<u64>().ok()?;
        let minor = parts.next()?.parse::<u64>().ok()?;
        parts.next()?;
        Some((major, minor))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_versions_that_honour_the_switches_are_used() {
        for good in [
            "codex-cli 0.174.0\n",
            "codex-cli 0.177.4",
            "codex-cli 0.180.0-alpha.2",
            "codex-cli 1.0.0",
        ] {
            assert!(recent(CliKind::Codex, good.as_bytes()), "{good}");
        }
        for bad in [
            "codex-cli 0.146.0",
            "codex-cli 0.173.9",
            "codex-cli 0.0.0",
            "codex-cli",
            "",
            "codex-cli 0.200",
        ] {
            assert!(!recent(CliKind::Codex, bad.as_bytes()), "{bad}");
        }
        for good in ["opencode v2.5.1\n", "2.5.0", "opencode v2.11.0"] {
            assert!(recent(CliKind::OpenCode, good.as_bytes()), "{good}");
        }
        for bad in [
            "1.14.30",
            "opencode v2.4.9",
            "opencode v3.0.0",
            "opencode",
            "",
        ] {
            assert!(!recent(CliKind::OpenCode, bad.as_bytes()), "{bad}");
        }
        // Too new or not readable is refused, but it is not "too old".
        for (kind, text, old) in [
            (CliKind::Codex, "codex-cli 0.146.0", true),
            (CliKind::Codex, "codex-cli", false),
            (CliKind::OpenCode, "opencode v2.4.9", true),
            (CliKind::OpenCode, "opencode v3.0.0", false),
            (CliKind::Claude, "1.0.0 (Claude Code)", false),
        ] {
            assert_eq!(too_old(kind, text.as_bytes()), old, "{text}");
        }
    }
}
