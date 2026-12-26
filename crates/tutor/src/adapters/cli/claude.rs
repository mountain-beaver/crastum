//! Claude Code `stream-json` event parser with per-block rollback on abandoned attempts.

use std::collections::BTreeMap;

use serde_json::Value;

use super::choice::started;
use super::{Parsed, classify_message, same_session};
use crate::adapters::{AdapterError, Collector, StopReason, claude_usage};

/// Per-message rollback state for Claude Code `stream-json`.
#[derive(Default)]
pub(super) struct ClaudeTrack {
    /// Text length in `out` when the current message started.
    start_len: usize,
    /// Block index -> text length in `out` when that block started.
    block_starts: BTreeMap<usize, usize>,
    /// Text length confirmed by `assistant` events so far.
    confirmed_len: usize,
    /// A rollback happened and replacement output has not completed yet.
    after_rollback: bool,
    /// Non-empty text was streamed after the last rollback.
    streamed_after_rollback: bool,
    /// Non-empty text was taken from a non-streamed `assistant` event after the last rollback.
    assistant_after_rollback: bool,
}

/// Parses one JSON event from `claude --output-format stream-json`.
pub(super) fn parse(
    v: &Value,
    p: &mut Parsed,
    out: &mut Collector<'_>,
) -> Result<(), AdapterError> {
    same_session(p, v.get("session_id").and_then(Value::as_str))?;
    match v.get("type").and_then(Value::as_str).unwrap_or("") {
        "system" => {
            started(v, out);
            Ok(())
        }
        "stream_event" => stream_event(v, p, out),
        "assistant" => assistant(v, p, out),
        "result" => result(v, p, out),
        _ => Ok(()),
    }
}

fn block_index(v: &Value, ptr: &str) -> Option<usize> {
    v.pointer(ptr)
        .and_then(Value::as_u64)
        .and_then(|i| usize::try_from(i).ok())
}

fn stream_event(v: &Value, p: &mut Parsed, out: &mut Collector<'_>) -> Result<(), AdapterError> {
    out.alive();
    let e = v.get("event").unwrap_or(&Value::Null);
    let block = e.pointer("/content_block/type").and_then(Value::as_str);
    if block.is_some_and(|b| !matches!(b, "text" | "thinking" | "redacted_thinking")) {
        return Err(AdapterError::ToolUse);
    }
    match e.get("type").and_then(Value::as_str) {
        Some("message_start") => message_start(p, out),
        Some("content_block_start") => {
            if let Some(idx) = block_index(e, "/index") {
                p.claude
                    .block_starts
                    .entry(idx)
                    .or_insert_with(|| out.text().len());
            }
        }
        Some("content_block_delta")
            if e.pointer("/delta/type").and_then(Value::as_str) == Some("text_delta") =>
        {
            content_block_delta(e, p, out)?;
        }
        Some("message_stop") => message_stop(v, e, p, out),
        _ => {}
    }
    if let Some(u) = claude_usage::at_start(e) {
        out.report_usage(&u);
    }
    Ok(())
}

fn message_start(p: &mut Parsed, out: &mut Collector<'_>) {
    // Second message_start without `abandoned_blocks`: drop unconfirmed blocks of the
    // previous message and keep confirmed ones.
    if out.text().len() > p.claude.confirmed_len {
        let cut = p.claude.confirmed_len;
        out.rewind(cut);
        p.final_text = None;
        p.claude.after_rollback = true;
        p.claude.streamed_after_rollback = false;
        p.claude.assistant_after_rollback = false;
    }
    let len = out.text().len();
    p.claude.start_len = len;
    p.claude.confirmed_len = len;
    p.claude.block_starts.clear();
}

fn content_block_delta(
    e: &Value,
    p: &mut Parsed,
    out: &mut Collector<'_>,
) -> Result<(), AdapterError> {
    let t = e
        .pointer("/delta/text")
        .and_then(Value::as_str)
        .ok_or(AdapterError::Malformed { what: "text_delta" })?;
    let idx = block_index(e, "/index").unwrap_or_else(|| {
        p.claude
            .block_starts
            .keys()
            .next_back()
            .copied()
            .unwrap_or(0)
    });
    p.claude
        .block_starts
        .entry(idx)
        .or_insert_with(|| out.text().len());
    out.push(t)?;
    if !t.is_empty() && p.claude.after_rollback {
        p.claude.streamed_after_rollback = true;
    }
    Ok(())
}

fn message_stop(v: &Value, e: &Value, p: &mut Parsed, out: &mut Collector<'_>) {
    let from = block_index(e, "/abandoned_blocks/from_block_index")
        .or_else(|| block_index(v, "/abandoned_blocks/from_block_index"));
    if let Some(from) = from {
        let cut = p
            .claude
            .block_starts
            .range(from..)
            .next()
            .map(|(_, &len)| len)
            .unwrap_or_else(|| out.text().len());
        out.rewind(cut);
        p.claude.block_starts.retain(|&idx, _| idx < from);
        p.claude.confirmed_len = p.claude.confirmed_len.min(out.text().len());
        p.final_text = None;
        p.claude.after_rollback = true;
        p.claude.streamed_after_rollback = false;
        p.claude.assistant_after_rollback = false;
    } else if p.claude.streamed_after_rollback || p.claude.assistant_after_rollback {
        p.claude.after_rollback = false;
    }
}

fn assistant(v: &Value, p: &mut Parsed, out: &mut Collector<'_>) -> Result<(), AdapterError> {
    // The program words its own failure as an assistant message. It is never reply text; the
    // `result` that follows carries the error.
    if v.get("error").is_some_and(Value::is_string)
        || v.get("is_api_error_message").and_then(Value::as_bool) == Some(true)
    {
        return Ok(());
    }
    let blocks = v.pointer("/message/content").and_then(Value::as_array);
    if blocks.into_iter().flatten().any(|b| {
        !matches!(
            b.get("type").and_then(Value::as_str),
            Some("text" | "thinking" | "redacted_thinking")
        )
    }) {
        return Err(AdapterError::ToolUse);
    }
    let text: String = blocks
        .into_iter()
        .flatten()
        .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
        .filter_map(|b| b.get("text").and_then(Value::as_str))
        .collect();
    if !text.is_empty() {
        if p.claude.after_rollback && !p.claude.streamed_after_rollback {
            push_suffix(out, &text)?;
            p.claude.assistant_after_rollback = true;
            p.claude.confirmed_len = out.text().len();
        } else {
            confirm_assistant(&mut p.claude, out.text(), &text);
        }
        p.final_text = Some(text);
    }
    Ok(())
}

fn result(v: &Value, p: &mut Parsed, out: &mut Collector<'_>) -> Result<(), AdapterError> {
    p.result_seen = true;
    p.usage = claude_usage::read(v.get("usage"));
    out.report_usage(&p.usage);
    let stop = v.get("stop_reason").and_then(Value::as_str);
    let is_error = v.get("is_error").and_then(Value::as_bool).unwrap_or(false);
    let text = v.get("result").and_then(Value::as_str).unwrap_or("");
    if stop == Some("refusal") {
        p.stop = Some(StopReason::Refusal);
        return Ok(());
    }
    if is_error || v.get("subtype").and_then(Value::as_str) != Some("success") {
        return Err(classify_message(text).unwrap_or(AdapterError::ProviderError));
    }
    if p.claude.after_rollback
        && !p.claude.streamed_after_rollback
        && !p.claude.assistant_after_rollback
    {
        // Nothing replaced the abandoned part. `result` may repeat a kept block, so it does
        // not prove that the reply is whole.
        return Err(AdapterError::Malformed { what: "abandoned" });
    }
    p.stop = Some(match stop {
        Some("max_tokens") => StopReason::MaxTokens,
        _ => StopReason::End,
    });
    if !text.is_empty() {
        p.final_text = Some(text.to_string());
    }
    Ok(())
}

/// Confirms streamed text matching an `assistant` event (per-block or cumulative payload).
fn confirm_assistant(c: &mut ClaudeTrack, streamed: &str, text: &str) {
    if let Some(unconfirmed) = streamed.get(c.confirmed_len..)
        && unconfirmed.starts_with(text)
    {
        c.confirmed_len += text.len();
    } else if let Some(msg) = streamed.get(c.start_len..)
        && msg.starts_with(text)
    {
        c.confirmed_len = c.confirmed_len.max(c.start_len + text.len());
    }
}

/// Appends replacement text after a rollback without duplicating a confirmed prefix in `out`.
fn push_suffix(out: &mut Collector<'_>, text: &str) -> Result<(), AdapterError> {
    let current = out.text();
    if !current.is_empty()
        && let Some(rest) = text.strip_prefix(current)
    {
        out.push(rest)
    } else {
        out.push(text)
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;

    use super::super::{CliKind, Parsed, take_line};
    use crate::adapters::{AdapterError, Collector, StreamPiece};

    fn collect_jsonl(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                collect_jsonl(&p, out);
            } else if p.extension().and_then(|e| e.to_str()) == Some("jsonl") {
                out.push(p);
            }
        }
    }

    fn has_key_like_token(text: &str) -> bool {
        text.split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-')))
            .any(|tok| {
                tok.starts_with("sk-")
                    || tok.starts_with("AIza")
                    || tok.starts_with("ghp_")
                    || (tok.len() >= 32
                        && tok.bytes().any(|b| b.is_ascii_digit())
                        && tok.bytes().any(|b| b.is_ascii_alphabetic()))
            })
    }

    fn check_fixture(name: &str, raw: &str) {
        assert!(!raw.contains("/home/"), "home path in {name}");
        assert!(!raw.contains("/Users/"), "macOS home path in {name}");
        assert!(!raw.contains("C:\\Users\\"), "Windows home path in {name}");
        assert!(!raw.contains('@'), "at-sign / email in {name}");
        assert!(!has_key_like_token(raw), "key-like token in {name}");

        let mut sink = |_: StreamPiece<'_>| {};
        let mut out = Collector::new(64 * 1024, Arc::new(AtomicBool::new(false)), &mut sink);
        let mut parsed = Parsed::default();
        let mut last_err = None;
        for line in raw.lines() {
            if let Err(e) = take_line(CliKind::Claude, true, line, &mut parsed, &mut out) {
                last_err = Some(e);
                break;
            }
        }
        if last_err.is_none()
            && parsed.result_seen
            && let Some(t) = &parsed.final_text
        {
            out.set_final(t).unwrap();
        }
        match name {
            "normal.jsonl" => {
                assert!(last_err.is_none(), "{name}: {last_err:?}");
                assert!(parsed.result_seen);
                assert_eq!(out.text(), "Two plus two is four.");
            }
            "abandoned_retry_stream.jsonl" | "abandoned_retry_no_stream.jsonl" => {
                assert!(last_err.is_none(), "{name}: {last_err:?}");
                assert!(parsed.result_seen);
                assert_eq!(out.text(), "Heat is energy in transfer.");
            }
            "abandoned_from_block_1.jsonl" => {
                assert!(last_err.is_none(), "{name}: {last_err:?}");
                assert!(parsed.result_seen);
                assert_eq!(out.text(), "First block. Second block.");
            }
            "second_message_start_unconfirmed.jsonl" => {
                assert!(last_err.is_none(), "{name}: {last_err:?}");
                assert!(parsed.result_seen);
                assert_eq!(out.text(), "Clean retry reply.");
            }
            "abandoned_then_error.jsonl" => {
                assert_eq!(last_err, Some(AdapterError::ProviderError));
                assert_eq!(out.text(), "");
            }
            "abandoned_then_nothing.jsonl" => {
                assert!(last_err.is_none());
                assert!(!parsed.result_seen);
                assert_eq!(out.text(), "");
            }
            "abandoned_then_api_error.jsonl" => {
                assert_eq!(last_err, Some(AdapterError::ProviderError));
                assert_eq!(out.text(), "", "the program's error text is not a reply");
            }
            "abandoned_then_result_only.jsonl" => {
                assert_eq!(
                    last_err,
                    Some(AdapterError::Malformed { what: "abandoned" })
                );
                assert_eq!(out.text(), "First block. ");
            }
            "abandoned_resumed.jsonl" => {
                assert!(last_err.is_none(), "{name}: {last_err:?}");
                assert!(parsed.result_seen);
                assert_eq!(out.text(), "First block. Second block, whole.");
            }
            // Recorded from Claude Code 2.1.354 against a local server that cuts the connection.
            "real_cut_once.jsonl" => {
                assert!(last_err.is_none(), "{name}: {last_err:?}");
                assert!(parsed.result_seen);
                assert_eq!(out.text(), "Part one. Part two, whole.");
            }
            // The server answers whole again, though the program asks to resume: the kept
            // block stays and the new message follows it.
            "real_two_blocks.jsonl" => {
                assert!(last_err.is_none(), "{name}: {last_err:?}");
                assert_eq!(out.text(), "Part one. Part one. Part two, whole.");
            }
            "real_always_error.jsonl" => {
                assert!(last_err.is_some());
                assert_eq!(out.text(), "", "the program's error text is not a reply");
            }
            "real_no_model.jsonl" => {
                assert_eq!(last_err, Some(AdapterError::CliModelUnavailable));
                assert_eq!(out.text(), "", "the program's error text is not a reply");
            }
            _ => panic!("{name}: say what this fixture must give"),
        }
    }

    #[test]
    fn cli_fixtures_parse_cleanly_and_contain_no_secrets() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cli");
        let mut files = Vec::new();
        collect_jsonl(&root, &mut files);
        files.sort();
        assert!(
            !files.is_empty(),
            "expected synthetic CLI fixtures under {}",
            root.display()
        );
        for path in &files {
            let raw = std::fs::read_to_string(path).unwrap();
            let name = path.file_name().unwrap().to_string_lossy();
            check_fixture(&name, &raw);
        }
    }
}
