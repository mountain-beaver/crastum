//! The sign-in files of an isolated home. Unix links them; Windows, where a symlink needs a
//! privilege, hard-links or copies them and carries a refreshed token back afterwards.

use std::path::{Path, PathBuf};

/// Largest sign-in file handled.
const MAX_SIGN_IN_BYTES: u64 = 1024 * 1024;

struct Shared {
    original: PathBuf,
    private: PathBuf,
    before: Vec<u8>,
}

/// Writes changed files back when dropped: after the CLI's process tree has ended and
/// before the private folder is removed, so declare it between the two.
#[derive(Default)]
pub(super) struct SignIn {
    shared: Vec<Shared>,
}

impl SignIn {
    /// Makes `original` visible as `private`. Errors carry no path.
    pub(super) fn share(&mut self, original: &Path, private: &Path) -> std::io::Result<()> {
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(original, private)
        }
        #[cfg(not(unix))]
        {
            self.share_without_symlink(original, private, true)
        }
    }

    /// Hard link (same volume, no privilege) or else a copy. A CLI that replaces the file
    /// by rename breaks a hard link, so both are watched the same way.
    #[cfg(any(not(unix), test))]
    fn share_without_symlink(
        &mut self,
        original: &Path,
        private: &Path,
        try_link: bool,
    ) -> std::io::Result<()> {
        let before = read(original)?;
        if !(try_link && std::fs::hard_link(original, private).is_ok()) {
            std::fs::write(private, &before)?;
        }
        self.shared.push(Shared {
            original: original.to_path_buf(),
            private: private.to_path_buf(),
            before,
        });
        Ok(())
    }
}

fn read(path: &Path) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let mut data = Vec::new();
    std::fs::File::open(path)?
        .take(MAX_SIGN_IN_BYTES + 1)
        .read_to_end(&mut data)?;
    if data.len() as u64 > MAX_SIGN_IN_BYTES {
        return Err(std::io::ErrorKind::FileTooLarge.into());
    }
    Ok(data)
}

/// A killed program can leave half a file: it must not replace a whole one. A file that is
/// not JSON (an encrypted one) shows that only by its length.
fn whole(before: &[u8], now: &[u8]) -> bool {
    let json = |d: &[u8]| serde_json::from_slice::<serde_json::Value>(d).is_ok();
    if json(before) {
        json(now)
    } else {
        !now.is_empty() && now.len() >= before.len() / 10 * 9
    }
}

fn write_back(s: &Shared) -> std::io::Result<()> {
    use std::io::Write;
    let now = read(&s.private)?;
    // Only if nobody else signed in meanwhile.
    if now == s.before || !whole(&s.before, &now) || read(&s.original)? != s.before {
        return Ok(());
    }
    let target = std::fs::canonicalize(&s.original)?;
    let dir = target.parent().ok_or(std::io::ErrorKind::NotFound)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    file.write_all(&now)?;
    file.as_file().sync_all()?;
    file.persist(&target).map_err(|e| e.error)?;
    Ok(())
}

impl Drop for SignIn {
    fn drop(&mut self) {
        for s in &self.shared {
            // A failure leaves the old sign-in in place; there is no one to tell here.
            let _ = write_back(s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs `cli` on the private file and `meanwhile` on the original, then ends the guard.
    fn run(try_link: bool, cli: impl Fn(&Path), meanwhile: impl Fn(&Path)) -> (String, usize) {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real");
        let home = dir.path().join("home");
        std::fs::create_dir(&real).unwrap();
        std::fs::create_dir(&home).unwrap();
        let (original, private) = (real.join("auth.json"), home.join("auth.json"));
        std::fs::write(&original, r#"{"t":1}"#).unwrap();
        let mut guard = SignIn::default();
        guard
            .share_without_symlink(&original, &private, try_link)
            .unwrap();
        cli(&private);
        meanwhile(&original);
        drop(guard);
        (
            std::fs::read_to_string(&original).unwrap_or_default(),
            std::fs::read_dir(&real).unwrap().count(),
        )
    }

    fn replace(path: &Path, text: &str) {
        let next = path.with_extension("new");
        std::fs::write(&next, text).unwrap();
        std::fs::rename(&next, path).unwrap();
    }

    #[test]
    fn a_refreshed_token_is_carried_back() {
        let refresh = |p: &Path| std::fs::write(p, r#"{"t":2}"#).unwrap();
        for try_link in [true, false] {
            assert_eq!(run(try_link, refresh, |_| ()), (r#"{"t":2}"#.into(), 1));
            let renamed = run(try_link, |p| replace(p, r#"{"t":3}"#), |_| ());
            assert_eq!(renamed, (r#"{"t":3}"#.into(), 1));
        }
    }

    #[test]
    fn a_newer_sign_in_is_never_overwritten_and_half_a_file_never_written() {
        let refresh = |p: &Path| replace(p, r#"{"t":2}"#);
        let login = |p: &Path| replace(p, r#"{"t":9}"#);
        for try_link in [true, false] {
            assert_eq!(run(try_link, refresh, login).0, r#"{"t":9}"#);
            for broken in ["", r#"{"t":"#] {
                assert_eq!(
                    run(try_link, |p| replace(p, broken), |_| ()).0,
                    r#"{"t":1}"#
                );
            }
            // Signed out meanwhile: the file stays away.
            let gone = run(try_link, refresh, |p| std::fs::remove_file(p).unwrap());
            assert_eq!(gone, (String::new(), 0));
        }
    }
}
