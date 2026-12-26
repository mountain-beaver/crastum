//! Where programs are looked for, and the environment the adapters start from (D-108).
//!
//! An app started from a desktop icon gets a short `PATH`, so the login shell is asked for
//! its own one in the background and the usual install folders are added. The platform is
//! a parameter of the pure functions, so the Windows rules are tested on Linux.

use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::consent::is_windows_absolute;

/// Longest time the login shell may take.
const SHELL_LIMIT: Duration = Duration::from_secs(3);
/// Output of the login shell that is looked at.
const SHELL_OUTPUT_CAP: u64 = 256 * 1024;
/// How long output is still read after the shell has exited (a background job started by a
/// shell profile can keep the pipe open).
const DRAIN_LIMIT: Duration = Duration::from_millis(200);
/// Most Node versions of nvm added to `PATH`.
const MAX_NVM_VERSIONS: usize = 8;
/// Most distinct runnable candidates returned by [`find_all_in_path`].
const MAX_PATH_CANDIDATES: usize = 6;
/// Extensions Windows can start; others in `PATHEXT` need an interpreter.
const RUNNABLE: &[&str] = &[".com", ".exe", ".bat", ".cmd"];

/// The rules of which platform apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Os {
    Unix,
    Windows,
}

impl Os {
    pub(super) const HOST: Os = if cfg!(windows) { Os::Windows } else { Os::Unix };

    /// Whether two variable names are the same variable.
    pub(super) fn same_name(self, a: &str, b: &str) -> bool {
        match self {
            Os::Unix => a == b,
            Os::Windows => a.eq_ignore_ascii_case(b),
        }
    }

    fn list_separator(self) -> char {
        match self {
            Os::Unix => ':',
            Os::Windows => ';',
        }
    }

    fn dir_separator(self) -> char {
        match self {
            Os::Unix => '/',
            Os::Windows => '\\',
        }
    }

    fn is_absolute(self, path: &str) -> bool {
        match self {
            Os::Unix => path.starts_with('/'),
            Os::Windows => is_windows_absolute(path),
        }
    }
}

pub(super) fn env_get<'a>(os: Os, env: &'a [(String, String)], name: &str) -> Option<&'a str> {
    env.iter()
        .find(|(k, _)| os.same_name(k, name))
        .map(|(_, v)| v.as_str())
}

/// Splits a Windows `PATH`: `;` separates, quotes protect a `;`.
fn split_windows(value: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut quoted = false;
    for c in value.chars() {
        match c {
            '"' => quoted = !quoted,
            ';' if !quoted => out.push(String::new()),
            c => {
                if let Some(last) = out.last_mut() {
                    last.push(c);
                }
            }
        }
    }
    out
}

/// The absolute directories of a `PATH` value.
fn path_dirs(os: Os, value: &str) -> Vec<String> {
    let dirs: Vec<String> = if os == Os::HOST {
        std::env::split_paths(value)
            .filter_map(|p| p.into_os_string().into_string().ok())
            .collect()
    } else if os == Os::Windows {
        split_windows(value)
    } else {
        value.split(':').map(str::to_string).collect()
    };
    dirs.into_iter().filter(|d| os.is_absolute(d)).collect()
}

fn join(os: Os, dir: &str, name: &str) -> String {
    if dir.ends_with('/') || (os == Os::Windows && dir.ends_with('\\')) {
        format!("{dir}{name}")
    } else {
        format!("{dir}{}{name}", os.dir_separator())
    }
}

/// The file names tried for `program` in each directory.
fn file_names(os: Os, program: &str, env: &[(String, String)]) -> Vec<String> {
    if os == Os::Unix {
        return vec![program.to_string()];
    }
    let pathext = env_get(os, env, "PATHEXT")
        .filter(|v| !v.is_empty())
        .unwrap_or(".COM;.EXE;.BAT;.CMD");
    let mut exts: Vec<String> = pathext
        .split(';')
        .map(str::to_ascii_lowercase)
        .filter(|e| RUNNABLE.contains(&e.as_str()))
        .collect();
    // A real program before a script of the same name (stable: the rest keeps its order).
    exts.sort_by_key(|e| e != ".exe");
    let lower = program.to_ascii_lowercase();
    if RUNNABLE.iter().any(|e| lower.ends_with(e)) {
        return vec![program.to_string()];
    }
    // Never the bare name: npm puts a shell script there, which Windows cannot start.
    exts.iter().map(|e| format!("{program}{e}")).collect()
}

/// Candidates for `program` in the `PATH` of `env`, in lookup order.
fn candidates(os: Os, program: &str, env: &[(String, String)]) -> impl Iterator<Item = String> {
    let dirs = env_get(os, env, "PATH")
        .map(|p| path_dirs(os, p))
        .unwrap_or_default();
    let names = if dirs.is_empty() {
        Vec::new()
    } else {
        file_names(os, program, env)
    };
    dirs.into_iter()
        .flat_map(move |d| names.clone().into_iter().map(move |n| join(os, &d, &n)))
}

/// The first candidate for `program` in the `PATH` of `env` that `runnable` accepts.
pub(super) fn find_with(
    os: Os,
    program: &str,
    env: &[(String, String)],
    runnable: &dyn Fn(&str) -> bool,
) -> Option<PathBuf> {
    candidates(os, program, env)
        .find(|p| runnable(p))
        .map(PathBuf::from)
}

/// Every candidate for `program` in the `PATH` of `env` that `runnable` accepts, in order,
/// deduplicated by `canonical` (the first spelling stays), at most [`MAX_PATH_CANDIDATES`].
pub(super) fn find_all_with(
    os: Os,
    program: &str,
    env: &[(String, String)],
    runnable: &dyn Fn(&str) -> bool,
    canonical: &dyn Fn(&Path) -> Option<PathBuf>,
) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for p in candidates(os, program, env) {
        if !runnable(&p) {
            continue;
        }
        let path = PathBuf::from(p);
        let key = canonical(&path).unwrap_or_else(|| path.clone());
        if seen.insert(key) {
            out.push(path);
            if out.len() == MAX_PATH_CANDIDATES {
                break;
            }
        }
    }
    out
}

fn runnable(path: &str) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    let executable = {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode() & 0o111 != 0
    };
    #[cfg(not(unix))]
    let executable = true;
    meta.is_file() && executable
}

/// Finds `program` in the `PATH` of `env`, returning an absolute path.
pub fn find_in_path(program: &str, env: &[(String, String)]) -> Option<PathBuf> {
    find_with(Os::HOST, program, env, &runnable)
}

/// Finds every runnable `program` in the `PATH` of `env`, in order, deduplicated by
/// `canonicalize` (keeping the first spelling), at most [`MAX_PATH_CANDIDATES`].
pub fn find_all_in_path(program: &str, env: &[(String, String)]) -> Vec<PathBuf> {
    find_all_with(Os::HOST, program, env, &runnable, &|p| {
        std::fs::canonicalize(p).ok()
    })
}

/// Puts the folder of `program` first in the `PATH` of `env`: a Node shim needs the `node`
/// installed beside it.
pub(super) fn put_program_dir_first(os: Os, env: &mut Vec<(String, String)>, program: &str) {
    let cut = match os {
        Os::Unix => program.rfind('/'),
        Os::Windows => program.rfind(['/', '\\']),
    };
    let Some(cut) = cut else { return };
    // `/tool` and `C:\tool` live in the root, which keeps its separator.
    let dir = if cut == 0 || program[..cut].ends_with(':') {
        &program[..=cut]
    } else {
        &program[..cut]
    };
    let old = env_get(os, env, "PATH").unwrap_or("").to_string();
    let path = merge_path(os, dir, Some(&old), &[]);
    set_path(os, env, path);
}

fn set_path(os: Os, env: &mut Vec<(String, String)>, path: String) {
    env.retain(|(k, _)| !os.same_name(k, "PATH"));
    env.push(("PATH".into(), path));
}

/// Process `PATH`, then the login shell's, then the standard folders; absolute entries
/// only, no duplicates.
fn merge_path(os: Os, process: &str, login: Option<&str>, standard: &[String]) -> String {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let dirs = path_dirs(os, process)
        .into_iter()
        .chain(login.map(|l| path_dirs(os, l)).unwrap_or_default())
        .chain(standard.iter().filter(|d| os.is_absolute(d)).cloned());
    for dir in dirs {
        let key = match os {
            Os::Unix => dir.clone(),
            Os::Windows => dir.trim_end_matches(['\\', '/']).to_ascii_lowercase(),
        };
        if !seen.insert(key) {
            continue;
        }
        if dir.contains(os.list_separator()) {
            // Only Windows can quote a separator inside an entry.
            if os == Os::Windows {
                out.push(format!("\"{dir}\""));
            }
        } else {
            out.push(dir);
        }
    }
    out.join(&os.list_separator().to_string())
}

/// `v22.3.0` as numbers, so that v10 sorts above v9.
fn node_version(name: &str) -> Option<(u64, u64, u64)> {
    let mut parts = name.strip_prefix('v')?.split('.').map(str::parse);
    Some((
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    ))
}

/// The install folders of this platform that exist.
fn standard_dirs(os: Os, env: &[(String, String)]) -> Vec<String> {
    let var = |name| env_get(os, env, name).filter(|v| os.is_absolute(v));
    let mut dirs = Vec::new();
    match os {
        Os::Windows => {
            if let Some(a) = var("APPDATA") {
                dirs.push(join(os, a, "npm"));
            }
            if let Some(u) = var("USERPROFILE") {
                dirs.push(join(os, u, ".local\\bin"));
            }
        }
        Os::Unix => {
            dirs.push("/opt/homebrew/bin".into());
            dirs.push("/usr/local/bin".into());
            if let Some(home) = var("HOME") {
                dirs.push(join(os, home, ".local/bin"));
                dirs.push(join(os, home, ".volta/bin"));
                let nvm = join(os, home, ".nvm/versions/node");
                let mut versions: Vec<((u64, u64, u64), String)> = std::fs::read_dir(&nvm)
                    .into_iter()
                    .flatten()
                    .filter_map(|e| e.ok()?.file_name().into_string().ok())
                    .filter_map(|n| Some((node_version(&n)?, n)))
                    .collect();
                versions.sort_by(|a, b| b.cmp(a));
                dirs.extend(
                    versions
                        .iter()
                        .take(MAX_NVM_VERSIONS)
                        .map(|(_, n)| format!("{nvm}/{n}/bin")),
                );
            }
        }
    }
    dirs.retain(|d| Path::new(d).is_dir());
    dirs
}

enum Discovery {
    NotStarted,
    Running,
    Done(Option<String>),
}

static DISCOVERY: Mutex<Discovery> = Mutex::new(Discovery::NotStarted);
static DISCOVERED: Condvar = Condvar::new();

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Publishes the result when dropped, so a failed thread never leaves waiters hanging.
struct Publish(Option<String>);

impl Drop for Publish {
    fn drop(&mut self) {
        *lock(&DISCOVERY) = Discovery::Done(self.0.take());
        DISCOVERED.notify_all();
    }
}

/// Starts asking the login shell for its `PATH` in the background. Idempotent; returns at
/// once.
pub fn start_path_discovery() {
    {
        let mut state = lock(&DISCOVERY);
        if !matches!(*state, Discovery::NotStarted) {
            return;
        }
        *state = Discovery::Running;
    }
    let publish = Publish(None);
    // A thread that cannot start drops the closure, which publishes "nothing found".
    let _ = std::thread::Builder::new()
        .name("path-discovery".into())
        .spawn(move || {
            let mut publish = publish;
            if cfg!(unix) {
                publish.0 = usable_shell(std::env::var_os("SHELL").map(PathBuf::from))
                    .and_then(|shell| login_shell_path(&shell, SHELL_LIMIT));
            }
        });
}

/// Waits until discovery ended (`true`) or `limit` passed. `true` at once if it was never
/// started.
pub fn wait_path_discovery(limit: Duration) -> bool {
    let (state, _) = DISCOVERED
        .wait_timeout_while(lock(&DISCOVERY), limit, |s| matches!(s, Discovery::Running))
        .unwrap_or_else(PoisonError::into_inner);
    !matches!(*state, Discovery::Running)
}

/// The process environment with `PATH` replaced by the merged one. Never waits for the
/// discovery. Values that are not Unicode are left out.
pub fn host_env() -> Vec<(String, String)> {
    let mut env: Vec<(String, String)> = std::env::vars_os()
        .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?)))
        .collect();
    let login = match &*lock(&DISCOVERY) {
        Discovery::Done(path) => path.clone(),
        _ => None,
    };
    let process = env_get(Os::HOST, &env, "PATH").unwrap_or("").to_string();
    let standard = standard_dirs(Os::HOST, &env);
    let path = merge_path(Os::HOST, &process, login.as_deref(), &standard);
    set_path(Os::HOST, &mut env, path);
    env
}

fn usable_shell(shell: Option<PathBuf>) -> Option<PathBuf> {
    shell.filter(|s| s.is_absolute() && s.is_file())
}

/// Reads `env` output and keeps only the value of the last `PATH=` line in `found`; every
/// other line is dropped as soon as it is seen, since it may hold secrets.
fn keep_path_line(output: impl Read, found: &Mutex<Option<String>>) {
    use std::io::BufRead;
    let mut reader = std::io::BufReader::new(output.take(SHELL_OUTPUT_CAP));
    let mut line = Vec::new();
    let mut total = 0u64;
    loop {
        line.clear();
        let Ok(n @ 1..) = reader.read_until(b'\n', &mut line) else {
            return;
        };
        total += n as u64;
        let complete = line.ends_with(b"\n");
        // A line cut off by the cap would give a wrong last folder.
        if !complete && total >= SHELL_OUTPUT_CAP {
            return;
        }
        if let Some(value) = line.strip_prefix(b"PATH=") {
            let value = value.strip_suffix(b"\n").unwrap_or(value);
            if let Ok(value) = std::str::from_utf8(value) {
                *lock(found) = Some(value.to_string());
            }
        }
    }
}

/// The `PATH` of the login shell `shell`, within `limit`.
fn login_shell_path(shell: &Path, limit: Duration) -> Option<String> {
    let mut cmd = Command::new(shell);
    cmd.args(["-l", "-c", "env"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let deadline = Instant::now() + limit;
    let mut tries = 0;
    let mut child = loop {
        match cmd.spawn() {
            Ok(c) => break c,
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy && tries < 5 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(_) => return None,
        }
    };
    let found = Arc::new(Mutex::new(None));
    let (done, finished) = std::sync::mpsc::channel::<()>();
    let out = child.stdout.take()?;
    let kept = Arc::clone(&found);
    // Never joined: a job that left the process group may hold the pipe for good.
    std::thread::spawn(move || {
        keep_path_line(out, &kept);
        let _ = done.send(());
    });
    let exited = loop {
        match child.try_wait() {
            Ok(Some(_)) => break true,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            _ => break false,
        }
    };
    if !exited || finished.recv_timeout(DRAIN_LIMIT).is_err() {
        #[cfg(unix)]
        super::proc::kill_group(child.id());
        let _ = child.kill();
        let _ = child.wait();
        let _ = finished.recv_timeout(DRAIN_LIMIT);
    }
    lock(&found).take()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(v: &[(&str, &str)]) -> Vec<(String, String)> {
        v.iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect()
    }

    fn find_in(files: &[&str], program: &str, env: &[(String, String)]) -> Option<PathBuf> {
        find_with(Os::Windows, program, env, &|p| {
            files.iter().any(|f| f.eq_ignore_ascii_case(p))
        })
    }

    #[test]
    fn windows_path_splits_on_semicolons_and_keeps_absolute_folders() {
        let dirs = path_dirs(
            Os::Windows,
            r#"C:\a;"C:\b;c";relative;.;\rooted;C:drive;\\server\share\bin;"#,
        );
        assert_eq!(dirs, [r"C:\a", r"C:\b;c", r"\\server\share\bin"]);
    }

    #[test]
    fn windows_lookup_uses_pathext_and_never_the_npm_shell_script() {
        let env = vars(&[("Path", r"C:\npm;C:\other")]);
        let files = [r"C:\npm\claude", r"C:\npm\claude.cmd"];
        assert_eq!(
            find_in(&files, "claude", &env),
            Some(PathBuf::from(r"C:\npm\claude.cmd"))
        );
        assert_eq!(find_in(&files[..1], "claude", &env), None);
        let both = [r"C:\npm\claude.cmd", r"C:\npm\claude.exe"];
        assert_eq!(
            find_in(&both, "claude", &env),
            Some(PathBuf::from(r"C:\npm\claude.exe"))
        );
        // The first folder wins over the better extension in a later one.
        let spread = [r"C:\npm\claude.cmd", r"C:\other\claude.exe"];
        assert_eq!(
            find_in(&spread, "claude", &env),
            Some(PathBuf::from(r"C:\npm\claude.cmd"))
        );
        // PATHEXT in any case limits the extensions; a name with one is taken as is.
        let env = vars(&[("PATH", r"C:\npm"), ("PathExt", ".EXE;.JS")]);
        assert_eq!(find_in(&files, "claude", &env), None);
        assert_eq!(
            find_in(&files, "claude.cmd", &env),
            Some(PathBuf::from(r"C:\npm\claude.cmd"))
        );
    }

    #[cfg(unix)]
    #[test]
    fn unix_lookup_wants_an_executable_regular_file() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        std::fs::create_dir_all(a.join("tool")).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let env = vars(&[("PATH", &format!("relative:{}:{}", a.display(), b.display()))]);
        std::fs::write(b.join("tool"), "").unwrap();
        std::fs::set_permissions(b.join("tool"), std::fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(find_in_path("tool", &env), None);
        std::fs::set_permissions(b.join("tool"), std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(find_in_path("tool", &env), Some(b.join("tool")));
    }

    #[test]
    fn merged_path_keeps_order_and_drops_duplicates_and_relative_entries() {
        assert_eq!(
            merge_path(
                Os::Unix,
                "/usr/bin:rel:/bin",
                Some("/home/l/bin:/usr/bin"),
                &["/usr/local/bin".into(), "/bin".into()],
            ),
            "/usr/bin:/bin:/home/l/bin:/usr/local/bin"
        );
        assert_eq!(
            merge_path(
                Os::Windows,
                r"C:\A;c:\a\;rel",
                None,
                &[r"C:\B;x".into(), r"C:\a".into()],
            ),
            r#"C:\A;"C:\B;x""#
        );
    }

    #[test]
    fn program_folder_goes_first() {
        let mut env = vars(&[("Path", r"C:\x;C:\npm")]);
        put_program_dir_first(Os::Windows, &mut env, r"C:\npm\claude.cmd");
        assert_eq!(env, vars(&[("PATH", r"C:\npm;C:\x")]));
        let mut env = vars(&[("PATH", "/usr/bin")]);
        put_program_dir_first(Os::Unix, &mut env, "/opt/n/bin/gemini");
        assert_eq!(env, vars(&[("PATH", "/opt/n/bin:/usr/bin")]));
    }

    #[cfg(unix)]
    #[test]
    fn standard_folders_exist_and_newest_node_comes_first() {
        let home = tempfile::tempdir().unwrap();
        for d in [
            ".local/bin",
            ".nvm/versions/node/v9.1.0/bin",
            ".nvm/versions/node/v22.3.0/bin",
            ".nvm/versions/node/v10.0.0/bin",
            ".nvm/versions/node/junk/bin",
        ] {
            std::fs::create_dir_all(home.path().join(d)).unwrap();
        }
        let h = home.path().display().to_string();
        let dirs = standard_dirs(Os::Unix, &vars(&[("HOME", &h)]));
        let own: Vec<&str> = dirs.iter().filter_map(|d| d.strip_prefix(&h)).collect();
        assert_eq!(
            own,
            [
                "/.local/bin",
                "/.nvm/versions/node/v22.3.0/bin",
                "/.nvm/versions/node/v10.0.0/bin",
                "/.nvm/versions/node/v9.1.0/bin",
            ]
        );
    }

    #[cfg(unix)]
    fn shell(body: &str) -> (tempfile::TempDir, PathBuf) {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("shell");
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        (dir, path)
    }

    #[cfg(unix)]
    #[test]
    fn login_shell_path_survives_greetings_and_noise() {
        let (_d, s) = shell(
            "[ \"$1 $2 $3\" = '-l -c env' ] || exit 1\necho 'Welcome!'\necho PATH=/old\necho SECRET=x\necho PATH=/a:/b\nprintf 'Z=1'",
        );
        assert_eq!(login_shell_path(&s, SHELL_LIMIT).as_deref(), Some("/a:/b"));
        let (_d, s) = shell("echo nothing");
        assert_eq!(login_shell_path(&s, SHELL_LIMIT), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_hanging_shell_or_background_job_is_cut_off() {
        for tail in ["sleep 30", "sleep 30 &"] {
            let (d, s) = shell(&format!(
                "echo PATH=/a\nsleep 30 &\necho $! > \"$(dirname \"$0\")/pid\"\n{tail}"
            ));
            let t = Instant::now();
            assert_eq!(
                login_shell_path(&s, Duration::from_millis(500)).as_deref(),
                Some("/a")
            );
            assert!(t.elapsed() < Duration::from_secs(3));
            let pid = std::fs::read_to_string(d.path().join("pid")).unwrap();
            let gone = || {
                std::fs::read_to_string(format!("/proc/{}/stat", pid.trim())).map_or(true, |s| {
                    s.rsplit(')')
                        .next()
                        .is_some_and(|r| r.trim_start().starts_with(['Z', 'X']))
                })
            };
            let deadline = Instant::now() + Duration::from_secs(3);
            while !gone() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(20));
            }
            assert!(gone(), "a job of the shell outlived the discovery");
        }
    }

    #[test]
    fn shell_must_be_an_absolute_file_and_waiting_without_a_start_returns() {
        assert_eq!(usable_shell(None), None);
        assert_eq!(usable_shell(Some("bash".into())), None);
        assert_eq!(usable_shell(Some("/nonexistent/sh".into())), None);
        assert!(wait_path_discovery(Duration::ZERO));
    }

    #[cfg(unix)]
    #[test]
    fn find_all_keeps_order_dedupes_symlinks_ignores_relative_and_caps_at_six() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let root = tempfile::tempdir().unwrap();
        let make = |name: &str| {
            let d = root.path().join(name);
            std::fs::create_dir_all(&d).unwrap();
            let f = d.join("tool");
            std::fs::write(&f, "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
            (d, f)
        };
        let (d1, f1) = make("d1");
        // Symlink to f1 in an earlier directory: first spelling wins and does not count twice.
        let link_dir = root.path().join("link");
        std::fs::create_dir_all(&link_dir).unwrap();
        let link = link_dir.join("tool");
        symlink(&f1, &link).unwrap();

        let (d2, f2) = make("d2");
        let (d3, f3) = make("d3");
        let (d4, f4) = make("d4");
        let (d5, f5) = make("d5");
        let (d6, f6) = make("d6");
        let (d7, _f7) = make("d7");
        let path = [
            "relative".to_string(),
            link_dir.display().to_string(),
            d1.display().to_string(),
            d2.display().to_string(),
            d3.display().to_string(),
            d4.display().to_string(),
            d5.display().to_string(),
            d6.display().to_string(),
            d7.display().to_string(),
        ]
        .join(":");
        let env = vars(&[("PATH", &path)]);
        assert_eq!(
            find_all_in_path("tool", &env),
            vec![link, f2, f3, f4, f5, f6]
        );
    }

    #[test]
    fn windows_find_all_uses_pathext_dedupes_and_ignores_relative() {
        let env = vars(&[("Path", r"relative;C:\first;C:\alias;C:\second")]);
        let files = [
            r"C:\first\codex",
            r"C:\first\codex.cmd",
            r"C:\alias\codex.exe",
            r"C:\second\codex.exe",
        ];
        let found = find_all_with(
            Os::Windows,
            "codex",
            &env,
            &|p| files.iter().any(|f| f.eq_ignore_ascii_case(p)),
            &|p| {
                // Pretend C:\alias\codex.exe resolves to C:\first\codex.cmd.
                if p.to_str()
                    .is_some_and(|s| s.eq_ignore_ascii_case(r"C:\alias\codex.exe"))
                {
                    Some(PathBuf::from(r"c:\first\codex.cmd"))
                } else {
                    Some(PathBuf::from(p.to_string_lossy().to_ascii_lowercase()))
                }
            },
        );
        assert_eq!(
            found,
            vec![
                PathBuf::from(r"C:\first\codex.cmd"),
                PathBuf::from(r"C:\second\codex.exe"),
            ]
        );
    }
}
