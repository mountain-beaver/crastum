//! Anthropic Messages API, streaming (`POST /v1/messages`, `stream: true`).
//! Checked 2026-12-16 against the claude-api reference bundled with Claude Code 2.1.337
//! and platform.claude.com: headers `x-api-key`, `anthropic-version: 2026-10-21`; events
//! `message_start` (message id, input usage), `content_block_delta` (`text_delta`),
//! `message_delta` (`stop_reason`, cumulative `output_tokens`), `message_stop`, `error`,
//! `ping`; `stop_reason` `refusal` when the model declines.

use reqwest::header::{HeaderMap, HeaderValue};
use serde_json::{Value, json};

use super::http::{self, secret_header};
use super::{Adapter, AdapterError, BoxFuture, Collector, SseDecoder, StopReason, wire_cap};
use crate::consent::{
    ApprovedRequest, Destination, DestinationError, Effort, Payload, ProviderKind, default_effort,
};
use crate::meter::Usage;
use crate::secret::Secret;

/// API version header sent with every request.
pub const ANTHROPIC_VERSION: &str = "2026-10-21";

/// Anthropic Messages API adapter.
pub struct AnthropicAdapter {
    dest: Destination,
    key: Option<Secret>,
    effort: Option<&'static str>,
    client: reqwest::Client,
}

impl std::fmt::Debug for AnthropicAdapter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AnthropicAdapter")
            .field("dest", &self.dest)
            .field("key", &self.key)
            .finish()
    }
}

impl AnthropicAdapter {
    /// An adapter for `dest` (provider `anthropic`) with an in-memory key.
    pub fn new(
        dest: Destination,
        key: Option<Secret>,
    ) -> Result<AnthropicAdapter, DestinationError> {
        dest.check()?;
        if dest.provider != ProviderKind::Anthropic {
            return Err(DestinationError::BadUrl);
        }
        // The learner's level, else the app's: none for a model that takes none.
        let effort = dest
            .effort
            .or_else(|| default_effort(dest.provider, &dest.model))
            .map(Effort::as_str);
        Ok(AnthropicAdapter {
            dest,
            key,
            effort,
            client: http::client().map_err(|_| DestinationError::BadUrl)?,
        })
    }

    /// Sets `output_config.effort` (`None` omits it, for models without effort).
    pub fn with_effort(mut self, effort: Option<&'static str>) -> AnthropicAdapter {
        self.effort = effort;
        self
    }

    /// Whether requests go to Anthropic itself: a compatible server may refuse a field it does
    /// not know.
    fn official(&self) -> bool {
        reqwest::Url::parse(&self.dest.endpoint).is_ok_and(|u| {
            u.scheme() == "https"
                && u.host_str() == Some("api.anthropic.com")
                && u.port_or_known_default() == Some(443)
        })
    }

    /// The request. The instructions of a talk (`free`) are the same in every turn, so Anthropic
    /// is asked to keep them for five minutes: a write costs 1.25 of the input price, a read 0.1
    /// or less. Too short a text is not kept, without an error. The text sent is the same.
    fn body(&self, p: &Payload, max_tokens: u32, free: bool) -> Value {
        let system = if free && self.official() {
            json!([{"type": "text", "text": p.system, "cache_control": {"type": "ephemeral"}}])
        } else {
            json!(p.system)
        };
        let mut body = json!({
            "model": self.dest.model,
            "max_tokens": max_tokens,
            "system": system,
            "messages": [{"role": "user", "content": p.user}],
            "stream": true,
        });
        if let Some(e) = self.effort {
            body["output_config"] = json!({ "effort": e });
        }
        body
    }
}

fn num(v: &Value, ptr: &str) -> Option<u64> {
    v.pointer(ptr).and_then(Value::as_u64)
}

impl Adapter for AnthropicAdapter {
    fn destination(&self) -> &Destination {
        &self.dest
    }

    fn send<'a>(
        &'a self,
        req: &'a ApprovedRequest,
        out: &'a mut Collector<'_>,
    ) -> BoxFuture<'a, Result<(Usage, StopReason), AdapterError>> {
        Box::pin(async move {
            let key = self.key.as_ref().ok_or(AdapterError::MissingKey)?;
            let free = req.kind().is_free_text();
            let body = self.body(req.payload(), req.limits().max_output_tokens, free);
            let mut headers = HeaderMap::new();
            secret_header(&mut headers, "x-api-key", "", key)?;
            headers.insert(
                "anthropic-version",
                HeaderValue::from_static(ANTHROPIC_VERSION),
            );
            let url = http::join(&self.dest.endpoint, "/v1/messages");
            let resp = http::post(&self.client, &url, headers, body.to_string()).await?;

            let mut sse = SseDecoder::new();
            let mut usage = Usage::default();
            let mut stop = None;
            let mut message_id: Option<String> = None;
            let mut finished = false;
            http::lines(resp, wire_cap(&self.dest), |line| {
                let Some(ev) = sse.line(&line)? else {
                    return Ok(false);
                };
                let v: Value = serde_json::from_str(&ev.data)
                    .map_err(|_| AdapterError::Malformed { what: "not_json" })?;
                let ty = v.get("type").and_then(Value::as_str).unwrap_or("");
                if ev.event.as_deref().is_some_and(|e| e != ty) {
                    return Err(AdapterError::Malformed { what: "event_type" });
                }
                match ty {
                    "message_start" => {
                        out.alive();
                        let id = v
                            .pointer("/message/id")
                            .and_then(Value::as_str)
                            .ok_or(AdapterError::Malformed { what: "message_id" })?;
                        if message_id.as_deref().is_some_and(|m| m != id) {
                            return Err(AdapterError::MismatchedId);
                        }
                        message_id = Some(id.to_string());
                        if let Some(m) = v.pointer("/message/model").and_then(Value::as_str) {
                            out.report_model(m);
                        }
                        usage.input_tokens = num(&v, "/message/usage/input_tokens");
                        usage.cache_read_tokens = num(&v, "/message/usage/cache_read_input_tokens");
                        usage.cache_write_tokens =
                            num(&v, "/message/usage/cache_creation_input_tokens");
                        usage.output_tokens = num(&v, "/message/usage/output_tokens");
                        out.report_usage(&usage);
                    }
                    "content_block_delta" => {
                        if message_id.is_none() {
                            return Err(AdapterError::Malformed {
                                what: "delta_before_start",
                            });
                        }
                        if v.pointer("/delta/type").and_then(Value::as_str) == Some("text_delta") {
                            let t = v
                                .pointer("/delta/text")
                                .and_then(Value::as_str)
                                .ok_or(AdapterError::Malformed { what: "text_delta" })?;
                            out.push(t)?;
                        }
                    }
                    "message_delta" => {
                        if let Some(s) = v.pointer("/delta/stop_reason").and_then(Value::as_str) {
                            stop = Some(match s {
                                "end_turn" | "stop_sequence" => StopReason::End,
                                "max_tokens" => StopReason::MaxTokens,
                                "refusal" => StopReason::Refusal,
                                other => StopReason::Other(other.chars().take(40).collect()),
                            });
                        }
                        if let Some(n) = num(&v, "/usage/output_tokens") {
                            usage.output_tokens = Some(n);
                        }
                        if let Some(n) = num(&v, "/usage/input_tokens") {
                            usage.input_tokens = Some(n);
                        }
                        out.report_usage(&usage);
                    }
                    "message_stop" => {
                        finished = true;
                        return Ok(true);
                    }
                    "error" => return Err(AdapterError::ProviderError),
                    _ => {}
                }
                Ok(false)
            })
            .await?;
            if !finished {
                return Err(AdapterError::Malformed { what: "truncated" });
            }
            Ok((usage, stop.unwrap_or(StopReason::End)))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(endpoint: &str, free: bool) -> Value {
        let dest = Destination {
            provider: ProviderKind::Anthropic,
            endpoint: endpoint.to_owned(),
            model: "claude-haiku-5-5".to_owned(),
            args: Vec::new(),
            effort: None,
        };
        let payload = Payload {
            system: "Rules".to_owned(),
            user: "Question".to_owned(),
        };
        let adapter = AnthropicAdapter::new(dest, Some(Secret::new("k"))).unwrap();
        adapter.with_effort(None).body(&payload, 100, free)
    }

    #[test]
    fn only_a_talk_with_anthropic_itself_asks_for_the_cache() {
        let plain = json!({
            "model": "claude-haiku-5-5",
            "max_tokens": 100,
            "system": "Rules",
            "messages": [{"role": "user", "content": "Question"}],
            "stream": true,
        });
        let mut cached = plain.clone();
        cached["system"] =
            json!([{"type": "text", "text": "Rules", "cache_control": {"type": "ephemeral"}}]);
        for official in ["https://api.anthropic.com", "https://api.anthropic.com/"] {
            assert_eq!(body(official, true), cached, "{official}");
            assert_eq!(body(official, false), plain, "{official}");
        }
        for other in [
            "http://127.0.0.1:9",
            "https://api.anthropic.com.example.org",
            "https://example.org/api.anthropic.com",
            "https://api.anthropic.com:8443",
        ] {
            assert_eq!(body(other, true), plain, "{other}");
        }
    }
}
