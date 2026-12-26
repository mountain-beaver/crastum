//! Ollama on this computer (`POST {base}/api/chat`, NDJSON stream). Loopback only.
//! Checked 2026-12-16 with Context7 (docs.ollama.com API) and ollama 0.40.22 from the
//! flake: one JSON object per line with `message.content`; the last has `done: true`,
//! `done_reason`, `prompt_eval_count`, `eval_count`; a mid-stream failure is an object
//! with `error`. `format: "json"` asks for a JSON reply.

use reqwest::header::HeaderMap;
use serde_json::{Value, json};

use super::http;
use super::{Adapter, AdapterError, BoxFuture, Collector, StopReason, wire_cap};
use crate::consent::{ApprovedRequest, Destination, DestinationError, ProviderKind};
use crate::meter::Usage;

/// Ollama adapter (default endpoint `http://127.0.0.1:11434`).
#[derive(Debug)]
pub struct OllamaAdapter {
    dest: Destination,
    client: reqwest::Client,
}

/// The default local endpoint.
pub const OLLAMA_DEFAULT: &str = "http://127.0.0.1:11434";

impl OllamaAdapter {
    /// An adapter for `dest` (provider `ollama`, loopback endpoint).
    pub fn new(dest: Destination) -> Result<OllamaAdapter, DestinationError> {
        dest.check()?;
        if dest.provider != ProviderKind::Ollama {
            return Err(DestinationError::NotLoopback);
        }
        Ok(OllamaAdapter {
            dest,
            client: http::client().map_err(|_| DestinationError::BadUrl)?,
        })
    }
}

/// Ollama's default context window (Context7 `/ollama/ollama` FAQ, 2026-12-16).
const OLLAMA_DEFAULT_CTX: u64 = 4096;
/// Largest window asked for (qwen2.5 and most 4–8B models of D-35 support 32k).
const OLLAMA_MAX_CTX: u64 = 32_768;

/// The `num_ctx` to ask for when the prompt (about 3 bytes per token, rounded up) plus
/// the output budget would not fit the default window, which would silently drop the
/// start of the prompt; `None` keeps the server default (every ordinary skill request).
fn context_window(payload_bytes: usize, limits: crate::consent::Limits) -> Option<u64> {
    let need = (payload_bytes as u64).div_ceil(3) + u64::from(limits.max_output_tokens) + 256;
    (need > OLLAMA_DEFAULT_CTX)
        .then(|| need.div_ceil(1024).saturating_mul(1024).min(OLLAMA_MAX_CTX))
}

impl Adapter for OllamaAdapter {
    fn destination(&self) -> &Destination {
        &self.dest
    }

    fn send<'a>(
        &'a self,
        req: &'a ApprovedRequest,
        out: &'a mut Collector<'_>,
    ) -> BoxFuture<'a, Result<(Usage, StopReason), AdapterError>> {
        Box::pin(async move {
            let p = req.payload();
            let mut options = json!({"num_predict": req.limits().max_output_tokens});
            if let Some(n) = context_window(p.system.len() + p.user.len(), req.limits()) {
                options["num_ctx"] = json!(n);
            }
            let mut body = json!({
                "model": self.dest.model,
                "messages": [
                    {"role": "system", "content": p.system},
                    {"role": "user", "content": p.user}
                ],
                "stream": true,
                "options": options,
            });
            // A free chat reply is Markdown; every other kind is one JSON object.
            if !req.kind().is_free_text() {
                body["format"] = json!("json");
            }
            if let Some(effort) = self.dest.effort {
                body["think"] = json!(effort.as_str());
            }
            let url = http::join(&self.dest.endpoint, "/api/chat");
            let resp = http::post(&self.client, &url, HeaderMap::new(), body.to_string()).await?;
            let mut usage = Usage::default();
            let mut stop = StopReason::End;
            let mut model: Option<String> = None;
            let mut done = false;
            http::lines(resp, wire_cap(&self.dest), |line| {
                if line.trim().is_empty() {
                    return Ok(false);
                }
                let v: Value = serde_json::from_str(&line)
                    .map_err(|_| AdapterError::Malformed { what: "not_json" })?;
                if v.get("error").is_some() {
                    return Err(AdapterError::ProviderError);
                }
                out.alive();
                if let Some(m) = v.get("model").and_then(Value::as_str) {
                    match &model {
                        Some(first) if first != m => return Err(AdapterError::MismatchedId),
                        None => {
                            model = Some(m.to_string());
                            out.report_model(m);
                        }
                        _ => {}
                    }
                }
                if let Some(t) = v.pointer("/message/content").and_then(Value::as_str) {
                    out.push(t)?;
                }
                if v.get("done").and_then(Value::as_bool) == Some(true) {
                    usage.input_tokens = v.get("prompt_eval_count").and_then(Value::as_u64);
                    usage.output_tokens = v.get("eval_count").and_then(Value::as_u64);
                    out.report_usage(&usage);
                    stop = match v.get("done_reason").and_then(Value::as_str) {
                        Some("length") => StopReason::MaxTokens,
                        Some("stop") | None => StopReason::End,
                        Some(other) => StopReason::Other(other.chars().take(40).collect()),
                    };
                    done = true;
                    return Ok(true);
                }
                Ok(false)
            })
            .await?;
            if !done {
                return Err(AdapterError::Malformed { what: "truncated" });
            }
            Ok((usage, stop))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consent::Limits;

    #[test]
    fn the_window_grows_only_when_the_default_is_too_small() {
        assert_eq!(context_window(6_000, Limits::ORDINARY), None);
        let pack = Limits {
            max_output_tokens: 8000,
            ..Limits::ORDINARY
        };
        // 9000 bytes: 3000 tokens + 8000 + 256 = 11256, rounded up to 11 KiB tokens.
        assert_eq!(context_window(9_000, pack), Some(11_264));
        assert_eq!(context_window(10_000_000, pack), Some(OLLAMA_MAX_CTX));
    }
}
