//! The diagnostics file the learner can send with a bug report: versions, counts, provider
//! kinds and the local log. No learner text, key, path, endpoint or model name is read
//! into it, and every line is scrubbed of the home path and the user name.

use atlas_store::Inventory;
use atlas_tutor::consent::ProviderKind;
use serde::Deserialize;
use tauri::{AppHandle, Manager, State};

use crate::commands::{CommandError, SavedFile, logged, save_dialog, utc_date, write_atomically};
use crate::store::{AppStore, now};

/// Replaces the home path with `~` and the user name with `<user>`.
#[derive(Debug, Default)]
pub struct Scrubber {
    /// Spellings of the home path.
    homes: Vec<String>,
    users: Vec<String>,
    /// Windows file names ignore case.
    fold: bool,
}

fn percent_encode(s: &str, keep: &[u8], upper: bool) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) || keep.contains(&b) {
                char::from(b).to_string()
            } else if upper {
                format!("%{b:02X}")
            } else {
                format!("%{b:02x}")
            }
        })
        .collect()
}

/// The length of `needle` at the start of `text`, when it is there.
fn prefix_len(text: &str, needle: &str, fold: bool) -> Option<usize> {
    let mut chars = text.chars();
    let mut len = 0;
    for n in needle.chars() {
        let c = chars.next()?;
        if c != n && !(fold && c.to_lowercase().eq(n.to_lowercase())) {
            return None;
        }
        len += c.len_utf8();
    }
    Some(len)
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Whether a word may start after `before` (a `%2F` escape counts as a separator).
fn starts_word(before: &str) -> bool {
    let b = before.as_bytes();
    let escaped = b.len() >= 3
        && b[b.len() - 3] == b'%'
        && b[b.len() - 2..].iter().all(u8::is_ascii_hexdigit);
    escaped || !before.chars().next_back().is_some_and(word_char)
}

/// Replaces each `needle` that is not part of a longer word.
fn replace_word(line: &str, needle: &str, with: &str, fold: bool, start: bool) -> String {
    let mut out = String::with_capacity(line.len());
    let mut at = 0;
    while let Some(c) = line[at..].chars().next() {
        let found = prefix_len(&line[at..], needle, fold).filter(|len| {
            (!start || starts_word(&line[..at]))
                && !line[at + len..].chars().next().is_some_and(word_char)
        });
        match found {
            Some(len) => {
                out.push_str(with);
                at += len;
            }
            None => {
                out.push(c);
                at += c.len_utf8();
            }
        }
    }
    out
}

impl Scrubber {
    /// `home` is the home directory, `users` are further user names (`USER`, `USERNAME`),
    /// `windows` ignores case.
    pub fn new(home: Option<&str>, users: &[String], windows: bool) -> Scrubber {
        let home = home.unwrap_or("").trim_end_matches(['/', '\\']);
        let mut homes = Vec::new();
        if home.len() > 1 {
            let slash = home.replace('\\', "/");
            let back = home.replace('/', "\\");
            // As it is, and as `{:?}` and JSON print it.
            homes.extend([back.replace('\\', "\\\\"), slash.clone(), back.clone()]);
            for spelling in [&slash, &back] {
                for upper in [true, false] {
                    homes.push(percent_encode(spelling, b"", upper));
                    homes.push(percent_encode(spelling, b"/:", upper));
                }
            }
            homes.sort_by_key(|h| std::cmp::Reverse(h.len()));
            homes.dedup();
        }
        let last = home.rsplit(['/', '\\']).next().unwrap_or("");
        let mut names: Vec<String> = std::iter::once(last)
            .chain(users.iter().map(String::as_str))
            .filter(|n| n.chars().count() >= 2)
            .map(str::to_owned)
            .collect();
        names.sort_by_key(|n| std::cmp::Reverse(n.len()));
        names.dedup();
        Scrubber {
            homes,
            users: names,
            fold: windows,
        }
    }

    /// One line without the home path and the user name.
    pub fn line(&self, line: &str) -> String {
        let mut out = line.to_owned();
        for home in &self.homes {
            out = replace_word(&out, home, "~", self.fold, false);
        }
        for user in &self.users {
            out = replace_word(&out, user, "<user>", self.fold, true);
        }
        out
    }
}

/// Everything the file is made of.
#[derive(Debug, Default)]
pub struct ReportInput {
    /// Schema of the open database.
    pub schema_version: Option<u32>,
    /// Counts of what the store holds.
    pub inventory: Option<Inventory>,
    /// Kinds of the saved providers, nothing else of them.
    pub providers: Vec<ProviderKind>,
    /// Code of the store's error, when it could not be read.
    pub store_error: Option<&'static str>,
    /// Log files, oldest first, as (name, text).
    pub logs: Vec<(String, String)>,
    /// What to hide.
    pub scrubber: Scrubber,
}

#[derive(Deserialize)]
struct KindOnly {
    kind: ProviderKind,
}

fn read_store(store: &AppStore, input: &mut ReportInput) -> Result<(), CommandError> {
    let status = store.with(|s| s.status())?;
    input.schema_version = Some(status.schema_version);
    input.inventory = Some(status.inventory);
    let settings = store.with(|s| s.tutor_settings())?;
    input.providers = settings
        .get("providers")
        .and_then(|v| Vec::<KindOnly>::deserialize(v).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|p| p.kind)
        .collect();
    Ok(())
}

/// Reads the store (which may be unavailable) and takes the log files.
pub fn gather(store: &AppStore, logs: Vec<(String, String)>, scrubber: Scrubber) -> ReportInput {
    let mut input = ReportInput {
        logs,
        scrubber,
        ..ReportInput::default()
    };
    if let Err(e) = read_store(store, &mut input) {
        input.store_error = Some(e.code);
    }
    input
}

fn name_of<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_else(|| "other".to_owned())
}

/// The text of the diagnostics file.
pub fn report(input: &ReportInput) -> String {
    let mut lines = vec![
        "Crastum diagnostics".to_owned(),
        format!("version: {}", env!("CARGO_PKG_VERSION")),
        format!("os: {}", std::env::consts::OS),
        format!("arch: {}", std::env::consts::ARCH),
        match input.schema_version {
            Some(v) => format!("schema: {v}"),
            None => "schema: unknown".to_owned(),
        },
        format!("store error: {}", input.store_error.unwrap_or("none")),
    ];
    if let Some(Ok(serde_json::Value::Object(counts))) =
        input.inventory.as_ref().map(serde_json::to_value)
    {
        lines.extend(counts.iter().map(|(k, v)| format!("{k}: {v}")));
    }
    let kinds: Vec<String> = input.providers.iter().map(name_of).collect();
    lines.push(match kinds.is_empty() {
        true => "providers: none".to_owned(),
        false => format!("providers: {}", kinds.join(", ")),
    });
    for (name, text) in &input.logs {
        lines.push(String::new());
        lines.push(format!("--- {name} ---"));
        lines.extend(text.lines().map(str::to_owned));
    }
    let mut out = String::new();
    for line in &lines {
        out.push_str(&input.scrubber.line(line));
        out.push('\n');
    }
    out
}

fn scrubber_of(app: &AppHandle) -> Scrubber {
    let home = app.path().home_dir().ok();
    let users: Vec<String> = ["USER", "USERNAME"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .collect();
    Scrubber::new(
        home.as_deref().and_then(std::path::Path::to_str),
        &users,
        cfg!(windows),
    )
}

/// Writes the diagnostics file where the learner says in the native save dialog. `null`
/// when cancelled.
#[tauri::command]
pub async fn diagnostics_export(
    app: AppHandle,
    store: State<'_, AppStore>,
) -> Result<Option<SavedFile>, CommandError> {
    let store = store.inner().clone();
    let r = tauri::async_runtime::spawn_blocking(move || {
        let input = gather(&store, crate::log::files(), scrubber_of(&app));
        let text = report(&input);
        let name = format!("crastum-diagnostics-{}.txt", utc_date(now().0));
        match save_dialog(&app, name, ("Text", &["txt"]))? {
            None => Ok(None),
            Some(path) => write_atomically(&path, text.as_bytes()).map(Some),
        }
    })
    .await
    .map_err(|_| CommandError::internal())
    .and_then(|r| r);
    logged("diagnostics_export", r)
}
