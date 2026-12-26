//! Usage and cost meter (D-65). Tokens come from the provider's own usage fields. A cost is
//! estimated only for a known API price from the dated table below; CLI tools, custom
//! endpoints and unknown models are "unknown", never "free". A [`MeterRecord`] is also the
//! only per-request log line (HARNESS.md step 6: request ID, skill, outcome, duration,
//! usage; never secrets or learner text).

use serde::{Deserialize, Serialize};

use crate::consent::{Destination, ProviderKind};
use crate::registry::SkillId;

/// Tokens reported by a provider. `None` where the provider reported nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Usage {
    /// Uncached input tokens.
    pub input_tokens: Option<u64>,
    /// Output tokens.
    pub output_tokens: Option<u64>,
    /// Input tokens read from a prompt cache.
    pub cache_read_tokens: Option<u64>,
    /// Input tokens written to a prompt cache.
    pub cache_write_tokens: Option<u64>,
}

impl Usage {
    /// Every input token the request was charged for: uncached, cache reads and cache
    /// writes. Saturating: a hostile or corrupt count can never wrap around.
    pub fn total_input(&self) -> u64 {
        self.input_tokens
            .unwrap_or(0)
            .saturating_add(self.cache_read_tokens.unwrap_or(0))
            .saturating_add(self.cache_write_tokens.unwrap_or(0))
    }

    /// Output tokens, 0 when not reported.
    pub fn total_output(&self) -> u64 {
        self.output_tokens.unwrap_or(0)
    }

    /// Takes every figure `newer` reports and keeps the rest: providers repeat usage as
    /// a stream goes on (Anthropic reports input at the start and output at the end),
    /// and a later figure replaces an earlier one.
    pub fn update(&mut self, newer: &Usage) {
        let take = |slot: &mut Option<u64>, n: Option<u64>| {
            if n.is_some() {
                *slot = n;
            }
        };
        take(&mut self.input_tokens, newer.input_tokens);
        take(&mut self.output_tokens, newer.output_tokens);
        take(&mut self.cache_read_tokens, newer.cache_read_tokens);
        take(&mut self.cache_write_tokens, newer.cache_write_tokens);
    }

    /// Whether the provider reported nothing at all.
    pub fn is_empty(&self) -> bool {
        *self == Usage::default()
    }
}

/// Date the price table was checked.
pub const PRICE_TABLE_DATE: &str = "2026-12-22";
/// Where the prices come from.
pub const PRICE_TABLE_SOURCE: &str = "https://platform.claude.com/docs/en/about-claude/pricing";
/// The only endpoint whose prices are known.
pub const ANTHROPIC_API: &str = "https://api.anthropic.com";

/// API price of one model in USD per million tokens.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Price {
    /// Model ID.
    pub model: &'static str,
    /// Base input.
    pub input: f64,
    /// Output.
    pub output: f64,
    /// Cache hits.
    pub cache_read: f64,
    /// 5-minute cache writes.
    pub cache_write: f64,
    /// Prompt length above which `long` applies (Haiku 5.5: 100,000 tokens).
    pub long_threshold: Option<u64>,
    /// Prices above the threshold: input, output, cache read, cache write.
    pub long: Option<[f64; 4]>,
}

/// Anthropic first-party API prices (standard tier, global routing), checked on
/// [`PRICE_TABLE_DATE`] at [`PRICE_TABLE_SOURCE`].
pub const PRICES: &[Price] = &[
    Price {
        model: "claude-haiku-5-5",
        input: 0.10,
        output: 0.50,
        cache_read: 0.01,
        cache_write: 0.125,
        long_threshold: Some(100_000),
        long: Some([0.50, 2.50, 0.05, 0.625]),
    },
    Price {
        model: "claude-haiku-4-5",
        input: 1.0,
        output: 5.0,
        cache_read: 0.10,
        cache_write: 1.25,
        long_threshold: None,
        long: None,
    },
    Price {
        model: "claude-sonnet-5-6",
        input: 2.0,
        output: 10.0,
        cache_read: 0.10,
        cache_write: 2.50,
        long_threshold: None,
        long: None,
    },
    Price {
        model: "claude-sonnet-5-5",
        input: 2.0,
        output: 10.0,
        cache_read: 0.10,
        cache_write: 2.50,
        long_threshold: None,
        long: None,
    },
    Price {
        model: "claude-sonnet-5",
        input: 2.0,
        output: 10.0,
        cache_read: 0.20,
        cache_write: 2.50,
        long_threshold: None,
        long: None,
    },
    Price {
        model: "claude-sonnet-4-6",
        input: 3.0,
        output: 15.0,
        cache_read: 0.30,
        cache_write: 3.75,
        long_threshold: None,
        long: None,
    },
    Price {
        model: "claude-opus-5-6",
        input: 4.0,
        output: 20.0,
        cache_read: 0.20,
        cache_write: 5.0,
        long_threshold: None,
        long: None,
    },
    Price {
        model: "claude-opus-5-5",
        input: 4.0,
        output: 20.0,
        cache_read: 0.20,
        cache_write: 5.0,
        long_threshold: None,
        long: None,
    },
    Price {
        model: "claude-opus-5",
        input: 5.0,
        output: 25.0,
        cache_read: 0.50,
        cache_write: 6.25,
        long_threshold: None,
        long: None,
    },
    Price {
        model: "claude-opus-4-8",
        input: 5.0,
        output: 25.0,
        cache_read: 0.50,
        cache_write: 6.25,
        long_threshold: None,
        long: None,
    },
    Price {
        model: "claude-fable-5-2",
        input: 8.0,
        output: 40.0,
        cache_read: 0.20,
        cache_write: 10.0,
        long_threshold: None,
        long: None,
    },
];

/// Why there is no dollar estimate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnknownCost {
    /// A CLI tool under the learner's subscription: usage counts against its limits.
    CliSubscription,
    /// A custom or OpenAI-compatible endpoint: its prices are not in the table.
    CustomEndpoint,
    /// A model that is not in the table.
    UnknownModel,
    /// The provider reported no usage.
    NoUsage,
}

/// Cost of one request.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Cost {
    /// Estimated from the dated table.
    Estimated {
        /// USD.
        usd: f64,
        /// Table date.
        table_date: &'static str,
        /// Table source.
        source: &'static str,
    },
    /// Runs on this computer (Ollama): no charge, uses local resources.
    Local,
    /// No estimate.
    Unknown {
        /// Why.
        reason: UnknownCost,
    },
    /// The local tutor: no model was used.
    None,
}

/// Estimates the cost of one request.
pub fn estimate(dest: &Destination, usage: &Usage) -> Cost {
    match dest.provider {
        ProviderKind::ClaudeCli
        | ProviderKind::GeminiCli
        | ProviderKind::CodexCli
        | ProviderKind::OpenCodeCli
        | ProviderKind::CustomCli => {
            return Cost::Unknown {
                reason: UnknownCost::CliSubscription,
            };
        }
        ProviderKind::Ollama => return Cost::Local,
        ProviderKind::OpenAiCompatible => {
            return Cost::Unknown {
                reason: UnknownCost::CustomEndpoint,
            };
        }
        ProviderKind::Anthropic => {}
    }
    if dest.endpoint.trim_end_matches('/') != ANTHROPIC_API {
        return Cost::Unknown {
            reason: UnknownCost::CustomEndpoint,
        };
    }
    let Some(p) = PRICES.iter().find(|p| p.model == dest.model) else {
        return Cost::Unknown {
            reason: UnknownCost::UnknownModel,
        };
    };
    let (Some(input), Some(output)) = (usage.input_tokens, usage.output_tokens) else {
        return Cost::Unknown {
            reason: UnknownCost::NoUsage,
        };
    };
    let read = usage.cache_read_tokens.unwrap_or(0);
    let write = usage.cache_write_tokens.unwrap_or(0);
    let prompt = input.saturating_add(read).saturating_add(write);
    let [pi, po, pr, pw] = match (p.long_threshold, p.long) {
        (Some(t), Some(l)) if prompt > t => l,
        _ => [p.input, p.output, p.cache_read, p.cache_write],
    };
    let usd = (input as f64 * pi + output as f64 * po + read as f64 * pr + write as f64 * pw) / 1e6;
    Cost::Estimated {
        usd,
        table_date: PRICE_TABLE_DATE,
        source: PRICE_TABLE_SOURCE,
    }
}

/// How a request ended, for the meter and the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutcomeKind {
    /// A validated output.
    Valid,
    /// The output failed its contract.
    Invalid,
    /// The provider refused.
    Refused,
    /// The learner withdrew.
    Cancelled,
    /// A time limit passed.
    TimedOut,
    /// Transport, process or protocol failure.
    Failed,
}

/// One request in the meter. These fields are all that is logged.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MeterRecord {
    /// Request ID.
    pub request_id: String,
    /// Skill.
    pub skill: SkillId,
    /// Adapter.
    pub provider: ProviderKind,
    /// Model.
    pub model: String,
    /// Outcome.
    pub outcome: OutcomeKind,
    /// Wall time.
    pub duration_ms: u64,
    /// Tokens.
    pub usage: Usage,
    /// Cost.
    pub cost: Cost,
}

/// Running totals for the session.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Meter {
    records: Vec<MeterRecord>,
}

/// Session totals.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Totals {
    /// Requests.
    pub requests: u64,
    /// Input tokens (uncached + cache read + cache write) where reported.
    pub input_tokens: u64,
    /// Output tokens where reported.
    pub output_tokens: u64,
    /// Sum of known estimates.
    pub estimated_usd: f64,
    /// Requests whose cost is unknown (shown next to the sum, never hidden).
    pub unknown_cost_requests: u64,
}

impl Meter {
    /// Adds a record.
    pub fn record(&mut self, r: MeterRecord) {
        self.records.push(r);
    }
    /// All records.
    pub fn records(&self) -> &[MeterRecord] {
        &self.records
    }
    /// Totals.
    pub fn totals(&self) -> Totals {
        let mut t = Totals::default();
        for r in &self.records {
            t.requests = t.requests.saturating_add(1);
            t.input_tokens = t.input_tokens.saturating_add(r.usage.total_input());
            t.output_tokens = t.output_tokens.saturating_add(r.usage.total_output());
            match r.cost {
                Cost::Estimated { usd, .. } => t.estimated_usd += usd,
                Cost::Unknown { .. } => {
                    t.unknown_cost_requests = t.unknown_cost_requests.saturating_add(1)
                }
                Cost::Local | Cost::None => {}
            }
        }
        t
    }
    /// One JSON line per record, the log format.
    pub fn log_lines(&self) -> Vec<String> {
        self.records
            .iter()
            .map(|r| serde_json::to_string(r).unwrap_or_default())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(p: ProviderKind, e: &str, m: &str) -> Destination {
        Destination {
            provider: p,
            endpoint: e.into(),
            model: m.into(),
            args: Vec::new(),
            effort: None,
        }
    }

    #[test]
    fn known_api_prices_only() {
        let u = Usage {
            input_tokens: Some(50_000),
            output_tokens: Some(1_000_000),
            ..Usage::default()
        };
        let c = estimate(
            &d(ProviderKind::Anthropic, ANTHROPIC_API, "claude-haiku-5-5"),
            &u,
        );
        assert!(
            matches!(c, Cost::Estimated { usd, .. } if (usd - 0.505).abs() < 1e-9),
            "{c:?}"
        );
        let long = Usage {
            input_tokens: Some(200_000),
            output_tokens: Some(0),
            ..Usage::default()
        };
        let c = estimate(
            &d(ProviderKind::Anthropic, ANTHROPIC_API, "claude-haiku-5-5"),
            &long,
        );
        assert!(matches!(c, Cost::Estimated { usd, .. } if (usd - 0.10).abs() < 1e-9));
        assert_eq!(
            estimate(
                &d(
                    ProviderKind::Anthropic,
                    "https://proxy.example",
                    "claude-haiku-5-5"
                ),
                &u
            ),
            Cost::Unknown {
                reason: UnknownCost::CustomEndpoint
            }
        );
        assert_eq!(
            estimate(&d(ProviderKind::Anthropic, ANTHROPIC_API, "claude-x"), &u),
            Cost::Unknown {
                reason: UnknownCost::UnknownModel
            }
        );
        assert_eq!(
            estimate(&d(ProviderKind::ClaudeCli, "/bin/claude", ""), &u),
            Cost::Unknown {
                reason: UnknownCost::CliSubscription
            }
        );
        assert_eq!(
            estimate(
                &d(
                    ProviderKind::OpenAiCompatible,
                    "https://api.openai.com/v1",
                    "gpt"
                ),
                &u
            ),
            Cost::Unknown {
                reason: UnknownCost::CustomEndpoint
            }
        );
        assert_eq!(
            estimate(&d(ProviderKind::Ollama, "http://127.0.0.1:11434", "q"), &u),
            Cost::Local
        );
        assert_eq!(
            estimate(
                &d(ProviderKind::Anthropic, ANTHROPIC_API, "claude-haiku-5-5"),
                &Usage::default()
            ),
            Cost::Unknown {
                reason: UnknownCost::NoUsage
            }
        );
    }

    #[test]
    fn totals_keep_unknown_visible() {
        let mut m = Meter::default();
        let rec = |cost, out| MeterRecord {
            request_id: "r".into(),
            skill: SkillId::Hint,
            provider: ProviderKind::Anthropic,
            model: "m".into(),
            outcome: OutcomeKind::Valid,
            duration_ms: 5,
            usage: Usage {
                input_tokens: Some(10),
                output_tokens: Some(out),
                ..Usage::default()
            },
            cost,
        };
        m.record(rec(
            Cost::Estimated {
                usd: 0.25,
                table_date: PRICE_TABLE_DATE,
                source: PRICE_TABLE_SOURCE,
            },
            3,
        ));
        m.record(rec(
            Cost::Unknown {
                reason: UnknownCost::CliSubscription,
            },
            4,
        ));
        let t = m.totals();
        assert_eq!(
            (
                t.requests,
                t.input_tokens,
                t.output_tokens,
                t.unknown_cost_requests
            ),
            (2, 20, 7, 1)
        );
        assert!((t.estimated_usd - 0.25).abs() < 1e-12);
        assert!(m.log_lines()[0].contains("\"request_id\":\"r\""));
    }

    #[test]
    fn token_sums_saturate_instead_of_wrapping() {
        let huge = Usage {
            input_tokens: Some(u64::MAX),
            output_tokens: Some(u64::MAX),
            cache_read_tokens: Some(u64::MAX),
            cache_write_tokens: Some(7),
        };
        assert_eq!(huge.total_input(), u64::MAX);
        let mut m = Meter::default();
        for _ in 0..3 {
            m.record(MeterRecord {
                request_id: "r".into(),
                skill: SkillId::Hint,
                provider: ProviderKind::Anthropic,
                model: "claude-haiku-5-5".into(),
                outcome: OutcomeKind::Valid,
                duration_ms: 1,
                usage: huge,
                cost: Cost::Unknown {
                    reason: UnknownCost::NoUsage,
                },
            });
        }
        let t = m.totals();
        assert_eq!(
            (t.requests, t.input_tokens, t.output_tokens),
            (3, u64::MAX, u64::MAX)
        );
        // The estimate takes the long-context tier (no wrap to a small prompt) and stays
        // a finite number.
        let c = estimate(
            &d(ProviderKind::Anthropic, ANTHROPIC_API, "claude-haiku-5-5"),
            &huge,
        );
        assert!(matches!(c, Cost::Estimated { usd, .. } if usd.is_finite() && usd > 1e6));
        // `update` keeps what the newer report does not repeat.
        let mut u = Usage {
            input_tokens: Some(10),
            output_tokens: Some(1),
            ..Usage::default()
        };
        u.update(&Usage {
            output_tokens: Some(40),
            ..Usage::default()
        });
        assert_eq!((u.input_tokens, u.output_tokens), (Some(10), Some(40)));
    }

    #[test]
    fn cli_local_custom_and_unknown_models() {
        let u = Usage {
            input_tokens: Some(10),
            output_tokens: Some(10),
            ..Usage::default()
        };
        for p in [
            ProviderKind::ClaudeCli,
            ProviderKind::GeminiCli,
            ProviderKind::CodexCli,
            ProviderKind::OpenCodeCli,
        ] {
            assert_eq!(
                estimate(&d(p, "/usr/bin/x", "m"), &u),
                Cost::Unknown {
                    reason: UnknownCost::CliSubscription
                }
            );
        }
        assert_eq!(
            estimate(&d(ProviderKind::Ollama, "http://127.0.0.1:11434", "q"), &u),
            Cost::Local
        );
        assert_eq!(
            estimate(
                &d(ProviderKind::Anthropic, ANTHROPIC_API, "claude-unknown-9"),
                &u
            ),
            Cost::Unknown {
                reason: UnknownCost::UnknownModel
            }
        );
        assert_eq!(
            estimate(
                &d(ProviderKind::Anthropic, ANTHROPIC_API, "claude-haiku-5-5"),
                &Usage::default()
            ),
            Cost::Unknown {
                reason: UnknownCost::NoUsage
            }
        );
    }

    #[test]
    fn long_prompt_tier_and_cache_tokens() {
        let dest = d(ProviderKind::Anthropic, ANTHROPIC_API, "claude-haiku-5-5");
        // 90k uncached + 20k cache read = 110k prompt: above the 100k threshold.
        let u = Usage {
            input_tokens: Some(90_000),
            output_tokens: Some(0),
            cache_read_tokens: Some(20_000),
            cache_write_tokens: None,
        };
        let Cost::Estimated { usd, .. } = estimate(&dest, &u) else {
            panic!()
        };
        let short = Usage {
            input_tokens: Some(90_000),
            output_tokens: Some(0),
            ..Usage::default()
        };
        let Cost::Estimated { usd: base, .. } = estimate(&dest, &short) else {
            panic!()
        };
        assert!((base - 0.009).abs() < 1e-9, "{base}");
        assert!(usd > base * 4.0, "long-context price applies: {usd}");
    }

    #[test]
    fn price_table_is_dated_and_sourced() {
        assert_eq!(PRICE_TABLE_DATE.len(), 10);
        assert!(PRICE_TABLE_SOURCE.starts_with("https://"));
        assert!(PRICES.iter().all(|p| p.input > 0.0 && p.output >= p.input));
    }
}
