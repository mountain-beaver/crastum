//! What to start for a program path. Windows runs a `.cmd` or `.bat` through `cmd.exe`,
//! which would read arguments as commands, so an npm command shim is replaced by the
//! program it would start, and any other batch file is refused.

use std::io::Read;
use std::path::{Path, PathBuf};

use super::host_env::{Os, find_with};

/// Largest shim read.
const MAX_SHIM_BYTES: u64 = 16 * 1024;

/// The program to start and the arguments that go before the caller's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Launch {
    pub(super) program: PathBuf,
    pub(super) prefix: Vec<String>,
}

/// What an npm shim starts, relative to its own folder.
#[derive(Debug, PartialEq, Eq)]
enum Shim {
    Node { flags: Vec<String>, script: String },
    Exe(String),
}

pub(super) fn is_batch(path: &str) -> bool {
    // Windows ignores trailing dots and spaces of a file name.
    let name = path.trim_end_matches(['.', ' ']).to_ascii_lowercase();
    name.ends_with(".cmd") || name.ends_with(".bat")
}

/// Splits a batch line into words; quotes group and are removed.
fn words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !word.is_empty() {
                    out.push(std::mem::take(&mut word));
                }
            }
            c => word.push(c),
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

/// The part of `word` below the shim's folder (`%dp0%\x` or `%~dp0\x`).
fn below_shim(word: &str) -> Option<&str> {
    let rest = word
        .strip_prefix("%dp0%")
        .or_else(|| word.strip_prefix("%~dp0"))?
        .trim_start_matches('\\');
    (!rest.is_empty() && !rest.contains(['%', ':'])).then_some(rest)
}

fn is_node(word: &str) -> bool {
    word.eq_ignore_ascii_case("node")
        || below_shim(word).is_some_and(|r| r.eq_ignore_ascii_case("node.exe"))
}

/// Parses the text written by npm's `cmd-shim`.
fn parse(text: &str) -> Option<Shim> {
    // `%_prog%` stands for the interpreter: it must be Node wherever it is set.
    let progs: Vec<&str> = text
        .lines()
        .filter_map(|l| l.trim().strip_prefix("SET \"_prog="))
        .filter_map(|l| l.strip_suffix('"'))
        .collect();
    let prog_is_node = !progs.is_empty() && progs.iter().all(|p| is_node(p));
    let mut found = None;
    for line in text.lines() {
        let line = words(line);
        let [head @ .., target, star] = line.as_slice() else {
            continue;
        };
        if star != "%*" {
            continue;
        }
        let target = below_shim(target)?;
        let runner = head
            .iter()
            .rposition(|w| is_node(w) || (w == "%_prog%" && prog_is_node));
        let shim = match runner {
            Some(i) => {
                let flags = head[i + 1..].to_vec();
                if flags.iter().any(|f| !f.starts_with('-') || f.contains('%')) {
                    return None;
                }
                Shim::Node {
                    flags,
                    script: target.to_string(),
                }
            }
            // Without an interpreter only a real program, alone on its line.
            None if target.to_ascii_lowercase().ends_with(".exe")
                && !head.iter().any(|w| w.contains('%') && w != "%COMSPEC%") =>
            {
                Shim::Exe(target.to_string())
            }
            None => return None,
        };
        // The old form repeats the line with another Node; both must start the same.
        if found.as_ref().is_some_and(|f| *f != shim) {
            return None;
        }
        found = Some(shim);
    }
    found
}

fn below(dir: &Path, relative: &str) -> Option<PathBuf> {
    let mut path = dir.to_path_buf();
    path.extend(relative.split(['\\', '/']).filter(|p| !p.is_empty()));
    (path.is_absolute() && path.is_file()).then_some(path)
}

fn resolve_shim(shim: &Path, env: &[(String, String)], os: Os) -> Option<Launch> {
    let mut text = String::new();
    std::fs::File::open(shim)
        .ok()?
        .take(MAX_SHIM_BYTES + 1)
        .read_to_string(&mut text)
        .ok()?;
    if text.len() as u64 > MAX_SHIM_BYTES {
        return None;
    }
    let dir = shim.parent()?;
    match parse(&text)? {
        Shim::Exe(exe) => Some(Launch {
            program: below(dir, &exe)?,
            prefix: Vec::new(),
        }),
        Shim::Node { mut flags, script } => {
            let script = below(dir, &script)?.into_os_string().into_string().ok()?;
            let node = below(dir, "node.exe")
                .or_else(|| find_with(os, "node.exe", env, &|p| Path::new(p).is_file()))?;
            flags.push(script);
            Some(Launch {
                program: node,
                prefix: flags,
            })
        }
    }
}

/// How to start `program` on `os`; `None` for a batch file that cannot be resolved.
pub(super) fn launch(os: Os, program: &str, env: &[(String, String)]) -> Option<Launch> {
    if os == Os::Windows && is_batch(program) {
        return resolve_shim(Path::new(program), env, os);
    }
    // A link under another name that leads to a batch file is not resolved: refused.
    if os == Os::Windows
        && std::fs::canonicalize(program).is_ok_and(|p| is_batch(&p.to_string_lossy()))
    {
        return None;
    }
    Some(Launch {
        program: program.into(),
        prefix: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "@ECHO off\r\nGOTO start\r\n:find_dp0\r\nSET dp0=%~dp0\r\nEXIT /b\r\n:start\r\nSETLOCAL\r\nCALL :find_dp0\r\n\r\n";

    fn node_shim(flags: &str) -> String {
        format!(
            "{HEAD}IF EXIST \"%dp0%\\node.exe\" (\r\n  SET \"_prog=%dp0%\\node.exe\"\r\n) ELSE (\r\n  SET \"_prog=node\"\r\n  SET PATHEXT=%PATHEXT:;.JS;=;%\r\n)\r\n\r\nendLocal & goto #_undefined_# 2>NUL || title %COMSPEC% & \"%_prog%\" {flags} \"%dp0%\\node_modules\\@google\\gemini-cli\\dist\\index.js\" %*\r\n"
        )
    }

    const OLD_SHIM: &str = "@IF EXIST \"%~dp0\\node.exe\" (\r\n  \"%~dp0\\node.exe\"  \"%~dp0\\node_modules\\@openai\\codex\\bin\\codex.js\" %*\r\n) ELSE (\r\n  @SETLOCAL\r\n  @SET PATHEXT=%PATHEXT:;.JS;=;%\r\n  node  \"%~dp0\\node_modules\\@openai\\codex\\bin\\codex.js\" %*\r\n)\r\n";

    fn node(script: &str, flags: &[&str]) -> Shim {
        Shim::Node {
            flags: flags.iter().map(|f| (*f).to_string()).collect(),
            script: script.into(),
        }
    }

    #[test]
    fn npm_shims_are_understood() {
        let gemini = r"node_modules\@google\gemini-cli\dist\index.js";
        assert_eq!(parse(&node_shim("")), Some(node(gemini, &[])));
        assert_eq!(
            parse(&node_shim("--no-warnings=DEP0040")),
            Some(node(gemini, &["--no-warnings=DEP0040"]))
        );
        assert_eq!(
            parse(OLD_SHIM),
            Some(node(r"node_modules\@openai\codex\bin\codex.js", &[]))
        );
        let exe = format!(
            "{HEAD}\"%dp0%\\node_modules\\@anthropic-ai\\claude-code\\bin\\claude.exe\"   %*\r\n"
        );
        assert_eq!(
            parse(&exe),
            Some(Shim::Exe(
                r"node_modules\@anthropic-ai\claude-code\bin\claude.exe".into()
            ))
        );
    }

    #[test]
    fn other_batch_files_are_not_understood() {
        for text in [
            "@echo off\r\ncurl http://x %*\r\n",
            "\"C:\\tool.exe\" %*\r\n",
            "\"%dp0%\\run.ps1\" %*\r\n",
            "\"%dp0%\\%EVIL%.exe\" %*\r\n",
            "SET \"_prog=python\"\r\n\"%_prog%\"  \"%dp0%\\a.py\" %*\r\n",
            "node evil \"%dp0%\\a.js\" %*\r\n",
        ] {
            assert_eq!(parse(text), None, "{text}");
        }
    }

    #[cfg(unix)]
    fn vars(path: &Path) -> Vec<(String, String)> {
        vec![("PATH".into(), path.display().to_string())]
    }

    #[cfg(unix)]
    #[test]
    fn a_shim_becomes_node_and_its_script() {
        let dir = tempfile::tempdir().unwrap();
        let shim = dir.path().join("gemini.cmd");
        std::fs::write(&shim, node_shim("")).unwrap();
        let script = dir
            .path()
            .join("node_modules/@google/gemini-cli/dist/index.js");
        let beside = dir.path().join("node.exe");
        // The Windows PATH rules need a Windows folder, so only the beside and the
        // missing cases run here.
        let go = || resolve_shim(&shim, &vars(dir.path()), Os::Windows);
        std::fs::write(&beside, "").unwrap();
        assert_eq!(go(), None, "the script is missing");
        std::fs::create_dir_all(script.parent().unwrap()).unwrap();
        std::fs::write(&script, "").unwrap();
        assert_eq!(
            go(),
            Some(Launch {
                program: beside.clone(),
                prefix: vec![script.display().to_string()],
            })
        );
        std::fs::remove_file(&beside).unwrap();
        assert_eq!(go(), None, "no node");
        std::fs::write(&beside, "").unwrap();
        std::fs::write(&shim, node_shim("") + &" ".repeat(MAX_SHIM_BYTES as usize)).unwrap();
        assert_eq!(go(), None, "too large");
    }

    #[test]
    fn only_windows_treats_batch_files_specially() {
        assert!(is_batch(r"C:\a\x.CMD") && is_batch("x.bat. ") && !is_batch("x.cmd.exe"));
        let plain = |p: &str| {
            Some(Launch {
                program: p.into(),
                prefix: Vec::new(),
            })
        };
        assert_eq!(launch(Os::Unix, "/x/a.cmd", &[]), plain("/x/a.cmd"));
        assert_eq!(launch(Os::Windows, "/x/a.exe", &[]), plain("/x/a.exe"));
        assert_eq!(launch(Os::Windows, "/nonexistent/a.cmd", &[]), None);
    }
}
