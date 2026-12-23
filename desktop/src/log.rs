//! The local log: `<data dir>/logs/crastum.log`, rotated to `.1` and `.2`. An event is a
//! fixed name with fields that cannot carry free text, so learner text, keys, paths and
//! provider details have no way in. Nothing here ever fails the caller.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Duration;

/// The folder of the log inside the data directory.
pub const LOG_DIR: &str = "logs";
/// The current log file; older ones are `.1` and `.2`.
pub const LOG_FILE: &str = "crastum.log";
/// Size at which the current file is rotated.
pub const MAX_FILE_BYTES: u64 = 512 * 1024;
/// Rotated files kept beside the current one.
const OLD_FILES: u32 = 2;
/// Longest code token.
const MAX_CODE: usize = 64;

/// The value of a field. There is no constructor from a borrowed or owned string: text is
/// either compiled in, or a checked code.
#[derive(Debug, Clone)]
pub struct Value(Repr);

#[derive(Debug, Clone)]
enum Repr {
    Text(&'static str),
    /// A checked code, or a source location made by the panic hook.
    Owned(String),
    Int(i64),
    Uint(u64),
    Bool(bool),
    Millis(u128),
}

impl Value {
    /// A code token (`[a-z0-9_]{1,64}`); anything else is logged as `other`.
    pub fn code(s: &str) -> Value {
        let ok = (1..=MAX_CODE).contains(&s.len())
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
        if ok {
            Value(Repr::Owned(s.to_owned()))
        } else {
            Value(Repr::Text("other"))
        }
    }
}

macro_rules! value_from {
    ($($t:ty => $variant:ident as $as:ty),*) => {$(
        impl From<$t> for Value {
            fn from(v: $t) -> Value {
                Value(Repr::$variant(<$as>::from(v)))
            }
        }
    )*};
}

value_from!(
    &'static str => Text as &'static str,
    i32 => Int as i64,
    i64 => Int as i64,
    u32 => Uint as u64,
    u64 => Uint as u64,
    bool => Bool as bool
);

impl From<Duration> for Value {
    fn from(v: Duration) -> Value {
        Value(Repr::Millis(v.as_millis()))
    }
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.0 {
            Repr::Text(s) => f.write_str(s),
            Repr::Owned(s) => f.write_str(s),
            Repr::Int(n) => write!(f, "{n}"),
            Repr::Uint(n) => write!(f, "{n}"),
            Repr::Bool(b) => write!(f, "{b}"),
            Repr::Millis(n) => write!(f, "{n}ms"),
        }
    }
}

/// One log folder.
#[derive(Debug)]
pub struct Logger {
    dir: PathBuf,
    write: Mutex<()>,
}

fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

fn numbered(dir: &Path, n: u32) -> PathBuf {
    match n {
        0 => dir.join(LOG_FILE),
        n => dir.join(format!("{LOG_FILE}.{n}")),
    }
}

/// `YYYY-MM-DDTHH:MM:SS.mmmZ`.
fn timestamp(ms: i64) -> String {
    let day = ms.rem_euclid(86_400_000);
    format!(
        "{}T{:02}:{:02}:{:02}.{:03}Z",
        crate::commands::utc_date(ms),
        day / 3_600_000,
        day / 60_000 % 60,
        day / 1000 % 60,
        day % 1000
    )
}

impl Logger {
    /// A log in `<data_dir>/logs/`, private to the user on Unix.
    pub fn new(data_dir: &Path) -> Logger {
        let dir = data_dir.join(LOG_DIR);
        let _ = create_private_dir(&dir);
        Logger {
            dir,
            write: Mutex::new(()),
        }
    }

    /// Appends one line.
    pub fn event(&self, name: &'static str, fields: &[(&'static str, Value)]) {
        let mut line = format!("{} {name}", timestamp(crate::store::now().0));
        for (key, value) in fields {
            line.push_str(&format!(" {key}={value}"));
        }
        line.push('\n');
        let _guard = self.write.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = self.append(line.as_bytes());
    }

    fn append(&self, line: &[u8]) -> std::io::Result<()> {
        let current = numbered(&self.dir, 0);
        let size = fs::metadata(&current).map(|m| m.len()).unwrap_or(0);
        if size > 0 && size + line.len() as u64 > MAX_FILE_BYTES {
            for n in (0..OLD_FILES).rev() {
                let _ = fs::rename(numbered(&self.dir, n), numbered(&self.dir, n + 1));
            }
        }
        let mut options = fs::OpenOptions::new();
        options.append(true).create(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        options.open(current)?.write_all(line)
    }

    /// The log files that exist, oldest first, as (file name, text).
    pub fn files(&self) -> Vec<(String, String)> {
        let _guard = self.write.lock().unwrap_or_else(PoisonError::into_inner);
        (0..=OLD_FILES)
            .rev()
            .filter_map(|n| {
                let path = numbered(&self.dir, n);
                let bytes = fs::read(&path).ok()?;
                let name = path.file_name()?.to_string_lossy().into_owned();
                Some((name, String::from_utf8_lossy(&bytes).into_owned()))
            })
            .collect()
    }
}

static LOG: OnceLock<Logger> = OnceLock::new();

/// Opens the process log in `<data_dir>/logs/`; later calls change nothing.
pub fn init(data_dir: &Path) {
    LOG.get_or_init(|| Logger::new(data_dir));
}

/// Appends to the process log; dropped before [`init`].
pub fn event(name: &'static str, fields: &[(&'static str, Value)]) {
    if let Some(log) = LOG.get() {
        log.event(name, fields);
    }
}

/// The files of the process log, oldest first.
pub fn files() -> Vec<(String, String)> {
    LOG.get().map(Logger::files).unwrap_or_default()
}

/// A source file reduced to its path inside the repository or the crate: never a path of
/// this machine.
pub fn source_path(file: &str) -> String {
    let file = file.replace('\\', "/");
    for marker in ["/registry/src/", "/git/checkouts/"] {
        if let Some((_, rest)) = file.split_once(marker)
            && let Some((_, inside)) = rest.split_once('/')
        {
            return inside.to_owned();
        }
    }
    if let Some((_, rest)) = file.split_once("/rustc/")
        && let Some((_, inside)) = rest.split_once('/')
    {
        return inside.to_owned();
    }
    let absolute = file.starts_with('/') || file.as_bytes().get(1) == Some(&b':');
    match file.rsplit_once('/') {
        Some((_, name)) if absolute => name.to_owned(),
        _ => file,
    }
}

/// Logs where a panic happened (never its message), then runs the earlier hook.
pub fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(at) = info.location() {
            let file = Value(Repr::Owned(source_path(at.file())));
            event("panic", &[("file", file), ("line", at.line().into())]);
        }
        previous(info);
    }));
}
