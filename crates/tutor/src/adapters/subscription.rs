//! What a signed-in program says about its subscription (D-130): the plan, the models it offers
//! and how much of its limits is used. Claude Code answers control requests on its input
//! (`initialize`, `get_usage`), Codex the requests of its `app-server`. No message is sent to a
//! model and no conversation is started. The program runs as isolated as for a question.
//!
//! The replies also hold the e-mail address, the organization and account IDs. Each value is
//! picked by name into [`Subscription`]; the rest is dropped with the line it came in.

use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::cli::CliKind;
use super::probe::{CliProbe, plan_word};
use super::proc::Tree;
use super::stream::LineSplitter;
use crate::consent::Destination;

/// Most output read from one program.
const MAX_BYTES: usize = 4 * 1024 * 1024;
/// Time for a program to end after its last answer.
const GOODBYE: Duration = Duration::from_secs(2);
/// Most models kept.
const MAX_MODELS: usize = 40;

/// One model of a program.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Model {
    /// What the program accepts as its model (`opus`, `gpt-6.3-astra`).
    pub id: String,
    /// The name it shows.
    pub name: String,
}

/// One limit of a subscription.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Limit {
    /// Length of its window in minutes: 300, 10080.
    pub minutes: u32,
    /// Used, in percent (0 to 100).
    pub used: u8,
    /// When the window starts anew (Unix seconds).
    pub resets_utc: Option<i64>,
}

/// What is known; everything is empty when the program does not say.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Subscription {
    /// The plan as one word (`max`, `plus`).
    pub plan: Option<String>,
    /// Models, in the order of the program, without hidden and outdated ones.
    pub models: Vec<Model>,
    /// Limits, the shortest window first.
    pub limits: Vec<Limit>,
}

/// Asks the program at `dest`, for at most `limit`. What has arrived by then counts.
pub async fn subscription(
    dest: &Destination,
    env: Vec<(String, String)>,
    limit: Duration,
) -> Subscription {
    let mut found = Subscription::default();
    let kind = match CliKind::of(dest.provider) {
        Some(k @ (CliKind::Claude | CliKind::Codex | CliKind::OpenCode)) => k,
        _ => return found,
    };
    let Ok(probe) = CliProbe::new(kind, dest, env) else {
        return found;
    };
    if kind == CliKind::OpenCode {
        // It says nothing about how much is used.
        let offer = tokio::time::timeout(limit, probe.opencode_offer()).await;
        if let Ok(Ok((plan, models))) = offer {
            (found.plan, found.models) = (Some(plan), models);
        }
        return found;
    }
    let _ = tokio::time::timeout(limit, talk(kind, &probe, &mut found)).await;
    found.limits.sort_by_key(|l| l.minutes);
    found
}

const CLAUDE_ARGS: [&str; 17] = [
    "-p",
    "--input-format",
    "stream-json",
    "--output-format",
    "stream-json",
    "--verbose",
    "--tools",
    "",
    "--strict-mcp-config",
    "--mcp-config",
    r#"{"mcpServers":{}}"#,
    "--safe-mode",
    "--restricted",
    "--disable-slash-commands",
    "--permission-mode",
    "dontAsk",
    "--no-session-persistence",
];

/// The requests, each with the ID its answer carries. Those after the first wait for its answer.
fn requests(kind: CliKind) -> Vec<Value> {
    let claude = |id: &str, subtype: &str| json!({"type": "control_request", "request_id": id, "request": {"subtype": subtype}});
    match kind {
        CliKind::Claude => vec![claude("1", "initialize"), claude("2", "get_usage")],
        _ => vec![
            json!({"id": 1, "method": "initialize", "params": {"clientInfo": {"name": "crastum", "title": "Crastum", "version": env!("CARGO_PKG_VERSION")}}}),
            json!({"method": "initialized"}),
            json!({"id": 2, "method": "model/list", "params": {"limit": MAX_MODELS}}),
            json!({"id": 3, "method": "account/rateLimits/read"}),
        ],
    }
}

async fn talk(kind: CliKind, probe: &CliProbe, found: &mut Subscription) -> Option<()> {
    let args: &[&str] = match kind {
        CliKind::Claude => &CLAUDE_ARGS,
        _ => &["app-server"],
    };
    let mut tree = Tree::spawn(probe.prepared(args).ok()?).await.ok()?;
    let (stdin, stdout, stderr) = tree.pipes();
    let (mut stdin, mut stdout) = (stdin?, stdout?);
    // A full pipe would stop the program.
    if let Some(mut err) = stderr {
        tokio::spawn(async move { tokio::io::copy(&mut err, &mut tokio::io::sink()).await });
    }
    let mut asked = requests(kind).into_iter();
    send(&mut stdin, &asked.next()?).await?;
    let mut waiting = asked.len() + 1 - usize::from(kind == CliKind::Codex);
    let mut lines = LineSplitter::new();
    let (mut buf, mut read) = (vec![0; 16 * 1024], 0);
    while waiting > 0 {
        let n = stdout.read(&mut buf).await.ok()?;
        read += n;
        if n == 0 || read > MAX_BYTES {
            return None;
        }
        for line in lines.push(&buf[..n]).ok()? {
            let Some((id, reply)) = reply(kind, &line) else {
                continue;
            };
            waiting = waiting.saturating_sub(1);
            if id == 1 {
                for r in asked.by_ref() {
                    send(&mut stdin, &r).await?;
                }
            }
            take(kind, id, &reply, found);
        }
    }
    // At the end of its input the program ends by itself, with a renewed sign-in written whole.
    drop(stdin);
    tokio::spawn(async move { tokio::io::copy(&mut stdout, &mut tokio::io::sink()).await });
    let _ = tokio::time::timeout(GOODBYE, tree.wait()).await;
    Some(())
}

async fn send(stdin: &mut (impl AsyncWriteExt + Unpin), v: &Value) -> Option<()> {
    stdin.write_all(format!("{v}\n").as_bytes()).await.ok()?;
    stdin.flush().await.ok()
}

/// The number and the content of an answer; a refused request has a `null` content. Anything
/// else on the line (events, requests of the program) is not an answer.
fn reply(kind: CliKind, line: &str) -> Option<(u64, Value)> {
    let mut v: Value = serde_json::from_str(line).ok()?;
    if kind == CliKind::Claude {
        if v.get("type")?.as_str()? != "control_response" {
            return None;
        }
        let r = v.get_mut("response")?;
        let id = r.get("request_id")?.as_str()?.parse().ok()?;
        return Some((
            id,
            r.get_mut("response").map(Value::take).unwrap_or_default(),
        ));
    }
    if v.get("method").is_some() {
        return None;
    }
    let id = v.get("id")?.as_u64()?;
    Some((id, v.get_mut("result").map(Value::take).unwrap_or_default()))
}

fn take(kind: CliKind, id: u64, v: &Value, found: &mut Subscription) {
    let plan = |k: &str| v.pointer(k).and_then(Value::as_str).and_then(plan_word);
    match (kind, id) {
        (CliKind::Claude, 1) => {
            // `default` is the choice of no model; an `overflow` one is an earlier version.
            found.models = models(v.get("models"), "value", |m| {
                m.get("value").and_then(Value::as_str) != Some("default") && !flag(m, "overflow")
            });
        }
        (CliKind::Claude, _) => {
            found.plan = plan("/subscription_type");
            let window = |name: &str, minutes| {
                let w = v.pointer("/rate_limits")?.get(name)?;
                let resets = w.get("resets_at").and_then(Value::as_str);
                limit(minutes, w.get("utilization")?, resets.and_then(unix))
            };
            found.limits = [window("five_hour", 300), window("seven_day", 10_080)]
                .into_iter()
                .flatten()
                .collect();
        }
        (_, 2) => found.models = models(v.get("data"), "id", |m| !flag(m, "hidden")),
        (_, 3) => {
            found.plan = plan("/rateLimits/planType");
            let window = |name: &str| {
                let w = v.pointer("/rateLimits")?.get(name)?;
                let minutes = w.get("windowDurationMins")?.as_u64()?;
                let resets = w.get("resetsAt").and_then(Value::as_i64);
                limit(u32::try_from(minutes).ok()?, w.get("usedPercent")?, resets)
            };
            found.limits = [window("primary"), window("secondary")]
                .into_iter()
                .flatten()
                .collect();
        }
        _ => {}
    }
}

fn flag(v: &Value, name: &str) -> bool {
    v.get(name).and_then(Value::as_bool) == Some(true)
}

fn models(list: Option<&Value>, id: &str, wanted: impl Fn(&Value) -> bool) -> Vec<Model> {
    let all = list.and_then(Value::as_array).map(Vec::as_slice);
    all.unwrap_or_default()
        .iter()
        .filter(|m| wanted(m))
        .filter_map(|m| {
            let id = m.get(id)?.as_str().filter(|s| model_id(s))?;
            let name = m.get("displayName").and_then(Value::as_str).map(str::trim);
            let name = name.filter(|n| {
                !n.is_empty() && n.chars().count() <= 60 && !n.chars().any(char::is_control)
            });
            Some(Model {
                id: id.to_owned(),
                name: name.unwrap_or(id).to_owned(),
            })
        })
        .take(MAX_MODELS)
        .collect()
}

/// What may become an argument of the program later: never an option of its own.
pub(super) fn model_id(s: &str) -> bool {
    s.len() <= 128
        && s.starts_with(|c: char| c.is_ascii_alphanumeric())
        && s.chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':' | '/' | '[' | ']')
        })
}

fn limit(minutes: u32, used: &Value, resets_utc: Option<i64>) -> Option<Limit> {
    let used = used.as_f64().filter(|u| u.is_finite())?;
    Some(Limit {
        minutes,
        used: used.clamp(0.0, 100.0).round() as u8,
        resets_utc: resets_utc.filter(|t| (0..=253_402_300_799).contains(t)),
    })
}

/// `2026-12-25T15:30:00+00:00` as Unix seconds; only in UTC, as Claude Code writes it.
fn unix(s: &str) -> Option<i64> {
    let (date, rest) = s.split_once('T')?;
    let time = rest.strip_suffix("+00:00").or(rest.strip_suffix('Z'))?;
    let time = time.split('.').next()?;
    let numbers = |s: &str, by: char| -> Option<[i64; 3]> {
        let v: Vec<i64> = s.split(by).map(|n| n.parse().ok()).collect::<Option<_>>()?;
        v.try_into().ok()
    };
    let [y, m, d] = numbers(date, '-')?;
    let [h, min, sec] = numbers(time, ':')?;
    let sane = (1970..=9999).contains(&y)
        && (1..=12).contains(&m)
        && (1..=31).contains(&d)
        && (0..24).contains(&h)
        && (0..60).contains(&min)
        && (0..=60).contains(&sec);
    if !sane {
        return None;
    }
    // Days from the civil date, with March as the first month.
    let y = if m <= 2 { y - 1 } else { y };
    let year_of_era = y.rem_euclid(400);
    let day_of_year = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = y.div_euclid(400) * 146_097 + day_of_era - 719_468;
    Some(days * 86_400 + h * 3600 + min * 60 + sec)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consent::ProviderKind;

    /// Asks a stand-in that answers each line of its input as `answers` says (shell `case`
    /// patterns), and returns what it was asked too.
    #[cfg(unix)]
    async fn ask(kind: ProviderKind, answers: &str, limit: Duration) -> (Subscription, String) {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let (path, log) = (dir.path().join("tool"), dir.path().join("log"));
        let body = format!(
            "#!/bin/sh\necho \"args $*\" > {log}\nwhile read -r line; do\n  echo \"$line\" >> {log}\n  case \"$line\" in\n{answers}\n  esac\ndone\necho end >> {log}\n",
            log = log.display()
        );
        std::fs::write(&path, body).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        let dest = Destination {
            provider: kind,
            endpoint: path.display().to_string(),
            model: String::new(),
            args: Vec::new(),
            effort: None,
        };
        let env = std::env::vars().filter(|(k, _)| k == "PATH").collect();
        let found = subscription(&dest, env, limit).await;
        (found, std::fs::read_to_string(&log).unwrap_or_default())
    }

    #[cfg(unix)]
    fn model(id: &str, name: &str) -> Model {
        Model {
            id: id.into(),
            name: name.into(),
        }
    }

    #[cfg(unix)]
    const CLAUDE: &str = r#"
*initialize*) echo '{"type":"system","subtype":"hook"}'
  echo '{"type":"control_response","response":{"subtype":"success","request_id":"1","response":{"account":{"email":"someone@example.org"},"models":[{"value":"default","displayName":"Default"},{"value":"opus","displayName":"Opus 5.6"},{"value":"claude-opus-5-5","displayName":"Opus 5.5","overflow":true},{"value":"--evil","displayName":"x"},{"value":"fable","displayName":""}]}}}' ;;
*get_usage*) echo '{"type":"control_response","response":{"subtype":"success","request_id":"2","response":{"subscription_type":"max","rate_limits":{"five_hour":{"utilization":13.8,"resets_at":"2026-12-25T15:30:00+00:00"},"seven_day":{"utilization":140,"resets_at":null},"seven_day_opus":null}}}}' ;;"#;

    #[cfg(unix)]
    #[tokio::test]
    async fn claude_code_tells_plan_models_and_limits_without_a_message() {
        let (s, asked) = ask(ProviderKind::ClaudeCli, CLAUDE, Duration::from_secs(10)).await;
        assert_eq!(s.plan.as_deref(), Some("max"));
        // Not `default`, no earlier version, nothing that reads as an option.
        assert_eq!(
            s.models,
            [model("opus", "Opus 5.6"), model("fable", "fable")]
        );
        let limit = |minutes, used, resets_utc| Limit {
            minutes,
            used,
            resets_utc,
        };
        assert_eq!(
            s.limits,
            [
                limit(300, 14, Some(1_798_212_600)),
                limit(10_080, 100, None)
            ]
        );
        assert!(asked.contains("--safe-mode --restricted"), "{asked}");
        assert!(!asked.contains("\"user\""), "a message went out: {asked}");
        assert!(asked.ends_with("end\n"), "it was not left to end: {asked}");
        assert!(!format!("{s:?}").contains("example.org"));
    }

    #[cfg(unix)]
    const CODEX: &str = r#"
*'"initialize"'*) echo '{"id":1,"result":{"userAgent":"x"}}' ;;
*model/list*) echo '{"method":"account/updated","params":{}}'
  echo '{"id":2,"result":{"data":[{"id":"gpt-6.3-astra","displayName":"GPT-6.3-Astra","hidden":false},{"id":"secret","displayName":"S","hidden":true}]}}' ;;
*rateLimits*) echo '{"id":3,"result":{"accountId":"a","rateLimits":{"planType":"plus","primary":{"usedPercent":0,"windowDurationMins":300,"resetsAt":1798220857},"secondary":{"usedPercent":100,"windowDurationMins":10080,"resetsAt":1798324864}}}}' ;;"#;

    #[cfg(unix)]
    #[tokio::test]
    async fn codex_tells_plan_models_and_limits_and_opens_no_conversation() {
        let (s, asked) = ask(ProviderKind::CodexCli, CODEX, Duration::from_secs(10)).await;
        assert_eq!(s.plan.as_deref(), Some("plus"));
        assert_eq!(s.models, [model("gpt-6.3-astra", "GPT-6.3-Astra")]);
        let used: Vec<_> = s.limits.iter().map(|l| (l.minutes, l.used)).collect();
        assert_eq!(used, [(300, 0), (10_080, 100)]);
        assert!(asked.starts_with("args app-server\n"), "{asked}");
        assert!(!asked.contains("thread/") && !asked.contains("turn/"));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn what_came_before_the_time_ran_out_counts() {
        let silent = CLAUDE.split("*get_usage*").next().unwrap();
        let limit = Duration::from_millis(600);
        let (s, _) = ask(ProviderKind::ClaudeCli, silent, limit).await;
        assert_eq!(s.models.len(), 2);
        assert_eq!((s.plan, s.limits.len()), (None, 0));
        let (s, _) = ask(ProviderKind::CodexCli, "*) echo not json ;;", limit).await;
        assert_eq!(s, Subscription::default());
        // A refused request is an answer without content.
        let refused = CODEX.replace(r#""id":3,"result""#, r#""id":3,"error""#);
        let started = std::time::Instant::now();
        let (s, _) = ask(ProviderKind::CodexCli, &refused, Duration::from_secs(10)).await;
        assert_eq!((s.models.len(), s.limits.len()), (1, 0));
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    /// The installed programs, by hand: `cargo test -p atlas-tutor --lib live_ -- --ignored
    /// --nocapture`. Sends no message.
    #[tokio::test]
    #[ignore = "asks the installed programs"]
    async fn live_subscriptions() {
        use crate::adapters::{find_in_path, host_env};
        for (kind, name) in [
            (ProviderKind::ClaudeCli, "claude"),
            (ProviderKind::CodexCli, "codex"),
        ] {
            let Some(path) = find_in_path(name, &host_env()) else {
                continue;
            };
            let dest = Destination {
                provider: kind,
                endpoint: path.display().to_string(),
                model: String::new(),
                args: Vec::new(),
                effort: None,
            };
            let at = std::time::Instant::now();
            let s = subscription(&dest, host_env(), Duration::from_secs(12)).await;
            println!("{name} {:?} {s:#?}", at.elapsed());
        }
    }

    #[test]
    fn a_time_in_utc_is_read_and_another_one_is_not() {
        assert_eq!(unix("2026-12-25T15:30:00+00:00"), Some(1_798_212_600));
        assert_eq!(unix("2028-02-29T00:00:00.123456Z"), Some(1_835_395_200));
        assert_eq!(unix("1970-01-01T00:00:00Z"), Some(0));
        for bad in [
            "",
            "2026-12-25",
            "2026-12-25T15:30:00+02:00",
            "2026-13-01T00:00:00Z",
            "aT:Z",
        ] {
            assert_eq!(unix(bad), None, "{bad}");
        }
    }
}
