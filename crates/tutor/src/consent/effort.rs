//! How long a model thinks: the levels, and which provider and model accept which. One
//! rule for what is offered, stored, shown and sent.
//!
//! Checked 2026-12-24:
//! - Claude Code: `claude --help` of 2.1.354 (`--effort low|medium|high|xhigh|max`) and the
//!   table of models at code.claude.com/docs/en/model-config;
//! - Anthropic API: platform.claude.com/docs/en/build-with-claude/effort;
//! - Codex: `codex debug models --bundled` of 0.177.4 (`supported_reasoning_levels`) and
//!   the `model_reasoning_effort` key of its configuration reference;
//! - OpenAI API: `reasoning_effort` of Chat Completions,
//!   developers.openai.com/api/docs/guides/reasoning (it may refuse `max`);
//! - OpenRouter: `reasoning.effort`, openrouter.ai/docs/guides/best-practices/reasoning-tokens;
//! - Ollama: `think` levels of gpt-oss, docs.ollama.com/capabilities/thinking.
//!
//! Gemini CLI and a custom program have no switch for it.

use serde::{Deserialize, Serialize};

use super::{ProviderKind, parse_endpoint};

/// A thinking level, from the quickest to the most thorough.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    /// Quickest.
    Low,
    /// Balanced.
    Medium,
    /// Thorough.
    High,
    /// Longer than `high`.
    Xhigh,
    /// The most the model has.
    Max,
}

impl Effort {
    /// The wire name, the same for every provider that takes one.
    pub fn as_str(self) -> &'static str {
        match self {
            Effort::Low => "low",
            Effort::Medium => "medium",
            Effort::High => "high",
            Effort::Xhigh => "xhigh",
            Effort::Max => "max",
        }
    }
}

use Effort::{High, Low, Max, Medium, Xhigh};

const NONE: &[Effort] = &[];
const TO_HIGH: &[Effort] = &[Low, Medium, High];
const TO_XHIGH: &[Effort] = &[Low, Medium, High, Xhigh];
const TO_MAX_NO_XHIGH: &[Effort] = &[Low, Medium, High, Max];
const ALL: &[Effort] = &[Low, Medium, High, Xhigh, Max];

/// The host of OpenAI's own API.
pub(crate) const OPENAI_HOST: &str = "api.openai.com";
/// The host of OpenRouter.
pub(crate) const OPENROUTER_HOST: &str = "openrouter.ai";

/// The levels a provider and its model accept, in order; empty when it cannot be set.
/// `model` empty means the program's own default.
pub fn effort_levels(kind: ProviderKind, endpoint: &str, model: &str) -> &'static [Effort] {
    let model = model.to_ascii_lowercase();
    match kind {
        ProviderKind::ClaudeCli => claude_cli(&model),
        ProviderKind::Anthropic => anthropic_api(&model),
        ProviderKind::CodexCli => codex(&model),
        ProviderKind::OpenAiCompatible => match parse_endpoint(endpoint) {
            Ok(e) if e.scheme == "https" && e.host == OPENAI_HOST => openai_api(&model),
            Ok(e) if e.scheme == "https" && e.host == OPENROUTER_HOST => openrouter(&model),
            _ => NONE,
        },
        ProviderKind::Ollama if model.starts_with("gpt-oss") => TO_HIGH,
        // OpenCode names its levels per model, as variants; they are not offered.
        ProviderKind::Ollama
        | ProviderKind::GeminiCli
        | ProviderKind::OpenCodeCli
        | ProviderKind::CustomCli => NONE,
    }
}

/// `claude-<family>-<major>[-<minor>]`: the version. A trailing date is not a minor.
fn claude_version(model: &str) -> Option<(&str, u32, u32)> {
    let mut parts = model.split('[').next()?.strip_prefix("claude-")?.split('-');
    let family = parts.next()?;
    let major = parts.next()?.parse().ok()?;
    let minor = parts
        .next()
        .filter(|p| p.len() <= 2)
        .and_then(|p| p.parse().ok())
        .unwrap_or(0);
    Some((family, major, minor))
}

/// The levels of a versioned Claude model; `None` for a name without a version.
fn claude_by_version(model: &str) -> Option<&'static [Effort]> {
    if model.starts_with("claude-3") {
        return Some(NONE);
    }
    if model.starts_with("claude-mythos-preview") {
        return Some(TO_MAX_NO_XHIGH);
    }
    let (family, major, minor) = claude_version(model)?;
    Some(match (major, minor) {
        v if v >= (4, 7) => ALL,
        (4, 6) => TO_MAX_NO_XHIGH,
        (4, 5) if family == "opus" => TO_HIGH,
        _ => NONE,
    })
}

fn anthropic_api(model: &str) -> &'static [Effort] {
    claude_by_version(model).unwrap_or(NONE)
}

/// Claude Code lowers a level the model lacks to the nearest one it has, so an alias, the
/// default and a name it may know better than this table get every level.
fn claude_cli(model: &str) -> &'static [Effort] {
    match claude_by_version(model) {
        // The program's own table lists no effort below 4.6.
        Some(TO_HIGH) => NONE,
        Some(levels) => levels,
        None => ALL,
    }
}

/// The level the app asks for when the learner chose none; `None` leaves it to the
/// provider. One rule for what is sent and what the picker says.
///
/// Haiku in Claude Code: `low`, after a blind comparison of 39 pairs of answers in
/// December 2026 (low better 18, its default better 11, equal 10; a third fewer output
/// tokens). The Anthropic API has had `low` from the start, except for a model known to
/// refuse the field. OpenRouter was not compared.
pub fn default_effort(kind: ProviderKind, model: &str) -> Option<Effort> {
    let model = model.to_ascii_lowercase();
    let low = match kind {
        ProviderKind::ClaudeCli => is_haiku(&model) && claude_cli(&model).contains(&Low),
        ProviderKind::Anthropic => !claude_by_version(&model).is_some_and(<[Effort]>::is_empty),
        _ => false,
    };
    low.then_some(Low)
}

/// The alias `haiku` or a versioned name of the family, also with a `[1m]` suffix.
fn is_haiku(model: &str) -> bool {
    model
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|part| part == "haiku")
}

/// `gpt-<major>[.<minor>][-name]`: the version (`gpt-4o` has none).
fn gpt_version(model: &str) -> Option<(u32, u32)> {
    let version = model.strip_prefix("gpt-")?.split('-').next()?;
    let (major, minor) = version.split_once('.').unwrap_or((version, "0"));
    Some((major.parse().ok()?, minor.parse().ok()?))
}

fn codex(model: &str) -> &'static [Effort] {
    if model.is_empty() {
        // The default changes with the program: what every model of its catalog takes.
        return TO_XHIGH;
    }
    match gpt_version(model) {
        Some(v) if v >= (5, 6) => ALL,
        Some(v) if v >= (5, 5) => TO_XHIGH,
        _ => TO_HIGH,
    }
}

fn openai_api(model: &str) -> &'static [Effort] {
    // The chat and pro variants take no level, or only one.
    if model.contains("-chat") || model.contains("-pro") {
        return NONE;
    }
    if ["o3", "o4"].iter().any(|p| model.starts_with(p)) || model == "o1" {
        return TO_HIGH;
    }
    match gpt_version(model) {
        Some(v) if v >= (5, 4) => TO_XHIGH,
        Some((5, _)) => TO_HIGH,
        _ => NONE,
    }
}

/// OpenRouter translates a level into the model's own terms (`vendor/model`).
fn openrouter(model: &str) -> &'static [Effort] {
    let name = model.split(':').next().unwrap_or(model);
    match name.split_once('/') {
        Some(("openai", m)) => openai_api(m),
        Some(("anthropic", m)) => anthropic_api(&m.replace('.', "-")),
        _ => NONE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ProviderKind::{
        Anthropic, ClaudeCli, CodexCli, CustomCli, GeminiCli, Ollama, OpenAiCompatible,
    };

    #[test]
    fn only_haiku_and_the_anthropic_api_have_a_default_of_ours() {
        for model in ["haiku", "Haiku", "haiku[1m]", "claude-haiku-5-5-20261001"] {
            assert_eq!(default_effort(ClaudeCli, model), Some(Low), "{model}");
        }
        // The program's own default, other families, a Haiku that takes no level.
        for model in [
            "",
            "opus",
            "claude-opus-5-6",
            "claude-haiku-4-5",
            "haikuish",
        ] {
            assert_eq!(default_effort(ClaudeCli, model), None, "{model}");
        }
        assert_eq!(default_effort(Anthropic, "claude-opus-5-6"), Some(Low));
        assert_eq!(default_effort(Anthropic, "claude-haiku-4-5"), None);
        for kind in [CodexCli, GeminiCli, CustomCli, Ollama, OpenAiCompatible] {
            assert_eq!(default_effort(kind, "haiku"), None, "{kind:?}");
        }
    }

    #[test]
    fn levels_follow_the_provider_and_the_model() {
        let cases: [(ProviderKind, &str, &[Effort]); 26] = [
            (ClaudeCli, "", ALL),
            (ClaudeCli, "opus", ALL),
            (ClaudeCli, "claude-opus-5-6[1m]", ALL),
            (ClaudeCli, "claude-sonnet-4-6", TO_MAX_NO_XHIGH),
            (ClaudeCli, "claude-opus-4-5", NONE),
            (ClaudeCli, "claude-haiku-4-5-20251001", NONE),
            (Anthropic, "claude-opus-5-6", ALL),
            (Anthropic, "claude-haiku-5-5", ALL),
            (Anthropic, "claude-opus-4-6", TO_MAX_NO_XHIGH),
            (Anthropic, "claude-opus-4-5-20251101", TO_HIGH),
            (Anthropic, "claude-sonnet-4-5-20250929", NONE),
            (Anthropic, "claude-sonnet-4-20250514", NONE),
            (Anthropic, "claude-3-5-haiku-latest", NONE),
            (Anthropic, "", NONE),
            (Anthropic, "something-else", NONE),
            (CodexCli, "", TO_XHIGH),
            (CodexCli, "gpt-6-sol", ALL),
            (CodexCli, "gpt-5.5", TO_XHIGH),
            (CodexCli, "gpt-5.1", TO_HIGH),
            (GeminiCli, "gemini-3-pro", NONE),
            (GeminiCli, "", NONE),
            (CustomCli, "opus", NONE),
            (Ollama, "gpt-oss:20b", TO_HIGH),
            (Ollama, "qwen3", NONE),
            (Ollama, "", NONE),
            (CodexCli, "local-model", TO_HIGH),
        ];
        for (kind, model, want) in cases {
            assert_eq!(effort_levels(kind, "", model), want, "{kind:?} {model}");
        }
    }

    #[test]
    fn a_server_gets_a_level_only_where_one_is_documented() {
        let openai = "https://api.openai.com/v1";
        let router = "https://openrouter.ai/api/v1";
        for (endpoint, model, want) in [
            (openai, "gpt-6-sol", TO_XHIGH),
            (openai, "gpt-5", TO_HIGH),
            (openai, "o3-mini", TO_HIGH),
            (openai, "o1-mini", NONE),
            (openai, "gpt-5-chat-latest", NONE),
            (openai, "gpt-5-pro", NONE),
            (openai, "gpt-4o", NONE),
            (openai, "gpt-4.1", NONE),
            (router, "anthropic/claude-opus-5.6", ALL),
            (router, "openai/gpt-5.5:nitro", TO_XHIGH),
            (router, "meta-llama/llama-4", NONE),
            (router, "gpt-6-sol", NONE),
            ("http://127.0.0.1:1234/v1", "gpt-6-sol", NONE),
            ("https://api.openai.com.example/v1", "gpt-6-sol", NONE),
            ("not a url", "gpt-6-sol", NONE),
        ] {
            let got = effort_levels(OpenAiCompatible, endpoint, model);
            assert_eq!(got, want, "{endpoint} {model}");
        }
    }

    #[test]
    fn the_names_are_the_ones_on_the_wire() {
        for e in ALL {
            assert_eq!(serde_json::to_value(e).unwrap(), e.as_str());
        }
        assert!(serde_json::from_str::<Effort>("\"ultra\"").is_err());
        assert!(serde_json::from_str::<Effort>("\"HIGH\"").is_err());
    }
}
