//! OpenAI-compatible chat completions, streaming (`POST {base}/chat/completions`), for
//! any endpoint the learner configures (OpenAI, a gateway, llama.cpp, vLLM, LM Studio).
//! Checked 2026-12-16 with Context7 (developers.openai.com API reference): SSE `data:`
//! chunks `chat.completion.chunk` with `choices[].delta.content`, `delta.refusal`,
//! `finish_reason`; `stream_options.include_usage` adds a last chunk with empty `choices`
//! and `usage.prompt_tokens` / `completion_tokens`; the stream ends with `data: [DONE]`.

use reqwest::header::HeaderMap;
use serde_json::{Value, json};

use super::http::{self, secret_header};
use super::{Adapter, AdapterError, BoxFuture, Collector, SseDecoder, StopReason};
use crate::consent::{
    ApprovedRequest, Destination, DestinationError, ProviderKind, parse_endpoint,
};
use crate::meter::Usage;
use crate::secret::Secret;

/// OpenAI-compatible adapter. The endpoint is the base URL including the version path,
/// for example `https://api.openai.com/v1` or `http://127.0.0.1:8080/v1`.
pub struct OpenAiAdapter {
    dest: Destination,
    key: Option<Secret>,
    client: reqwest::Client,
}

impl std::fmt::Debug for OpenAiAdapter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenAiAdapter")
            .field("dest", &self.dest)
            .field("key", &self.key)
            .finish()
    }
}

impl OpenAiAdapter {
    /// An adapter for `dest` (provider `open_ai_compatible`); the key is optional for
    /// local servers.
    pub fn new(dest: Destination, key: Option<Secret>) -> Result<OpenAiAdapter, DestinationError> {
        dest.check()?;
        if dest.provider != ProviderKind::OpenAiCompatible {
            return Err(DestinationError::BadUrl);
        }
        Ok(OpenAiAdapter {
            dest,
            key,
            client: http::client().map_err(|_| DestinationError::BadUrl)?,
        })
    }
}

impl Adapter for OpenAiAdapter {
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
            // api.openai.com wants max_completion_tokens; compatible servers know max_tokens.
            let official =
                parse_endpoint(&self.dest.endpoint).is_ok_and(|e| e.host == "api.openai.com");
            let limit_key = if official {
                "max_completion_tokens"
            } else {
                "max_tokens"
            };
            let mut body = json!({
                "model": self.dest.model,
                "messages": [
                    {"role": "system", "content": p.system},
                    {"role": "user", "content": p.user}
                ],
                "stream": true,
                "stream_options": {"include_usage": true},
            });
            body[limit_key] = json!(req.limits().max_output_tokens);
            let mut headers = HeaderMap::new();
            if let Some(k) = &self.key {
                secret_header(&mut headers, "authorization", "Bearer ", k)?;
            }
            let url = http::join(&self.dest.endpoint, "/chat/completions");
            let resp = http::post(&self.client, &url, headers, body.to_string()).await?;

            let mut sse = SseDecoder::new();
            let mut usage = Usage::default();
            let mut stop = None;
            let mut refused = false;
            let mut id: Option<String> = None;
            let mut done = false;
            http::lines(resp, |line| {
                let Some(ev) = sse.line(&line)? else {
                    return Ok(false);
                };
                if ev.data == "[DONE]" {
                    done = true;
                    return Ok(true);
                }
                let v: Value = serde_json::from_str(&ev.data)
                    .map_err(|_| AdapterError::Malformed { what: "not_json" })?;
                if v.get("error").is_some() {
                    return Err(AdapterError::ProviderError);
                }
                out.alive();
                if let Some(this) = v.get("id").and_then(Value::as_str) {
                    match &id {
                        Some(first) if first != this => return Err(AdapterError::MismatchedId),
                        None => id = Some(this.to_string()),
                        _ => {}
                    }
                }
                if let Some(u) = v.get("usage").filter(|u| u.is_object()) {
                    let prompt = u.get("prompt_tokens").and_then(Value::as_u64);
                    let cached = u
                        .pointer("/prompt_tokens_details/cached_tokens")
                        .and_then(Value::as_u64);
                    usage.input_tokens = prompt.map(|p| p.saturating_sub(cached.unwrap_or(0)));
                    usage.cache_read_tokens = cached;
                    usage.output_tokens = u.get("completion_tokens").and_then(Value::as_u64);
                    out.report_usage(&usage);
                }
                let choices = v.get("choices").and_then(Value::as_array);
                for c in choices.into_iter().flatten() {
                    if c.get("index").and_then(Value::as_u64).unwrap_or(0) != 0 {
                        return Err(AdapterError::Malformed {
                            what: "choice_index",
                        });
                    }
                    if let Some(t) = c.pointer("/delta/content").and_then(Value::as_str) {
                        out.push(t)?;
                    }
                    if c.pointer("/delta/refusal")
                        .and_then(Value::as_str)
                        .is_some_and(|r| !r.is_empty())
                    {
                        refused = true;
                    }
                    if let Some(f) = c.get("finish_reason").and_then(Value::as_str) {
                        stop = Some(match f {
                            "stop" => StopReason::End,
                            "length" => StopReason::MaxTokens,
                            "content_filter" => StopReason::Refusal,
                            other => StopReason::Other(other.chars().take(40).collect()),
                        });
                    }
                }
                Ok(false)
            })
            .await?;
            if !done {
                return Err(AdapterError::Malformed { what: "truncated" });
            }
            let stop = if refused {
                StopReason::Refusal
            } else {
                stop.unwrap_or(StopReason::End)
            };
            Ok((usage, stop))
        })
    }
}
