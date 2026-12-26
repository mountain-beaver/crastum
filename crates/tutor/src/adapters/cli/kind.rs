//! The programs Crastum can run, and how each is named elsewhere.

use crate::consent::ProviderKind;

/// Which CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CliKind {
    /// `claude -p` (Claude Code).
    Claude,
    /// Gemini CLI.
    Gemini,
    /// Codex CLI.
    Codex,
    /// OpenCode, locked by its configuration (`adapters::opencode`).
    OpenCode,
    /// A program the learner chose: fixed arguments ([`crate::consent::Destination::args`]), the prompt on
    /// stdin, the reply as plain UTF-8 text on stdout.
    Custom,
}

impl CliKind {
    /// Program name looked up in `PATH` (none for a custom CLI: the learner names it).
    pub fn program(self) -> Option<&'static str> {
        match self {
            CliKind::Claude => Some("claude"),
            CliKind::Gemini => Some("gemini"),
            CliKind::Codex => Some("codex"),
            CliKind::OpenCode => Some("opencode"),
            CliKind::Custom => None,
        }
    }

    /// The CLI of a provider kind, if it is one.
    pub fn of(kind: ProviderKind) -> Option<CliKind> {
        match kind {
            ProviderKind::ClaudeCli => Some(CliKind::Claude),
            ProviderKind::GeminiCli => Some(CliKind::Gemini),
            ProviderKind::CodexCli => Some(CliKind::Codex),
            ProviderKind::OpenCodeCli => Some(CliKind::OpenCode),
            ProviderKind::CustomCli => Some(CliKind::Custom),
            ProviderKind::Anthropic | ProviderKind::OpenAiCompatible | ProviderKind::Ollama => None,
        }
    }

    /// The variable that carries a key the learner entered for this CLI.
    pub fn key_env(self) -> Option<&'static str> {
        match self {
            CliKind::Claude => Some("ANTHROPIC_API_KEY"),
            CliKind::Gemini => Some("GEMINI_API_KEY"),
            CliKind::Codex => Some("CODEX_API_KEY"),
            // It has a key for each of its services, entered in the program itself.
            CliKind::OpenCode | CliKind::Custom => None,
        }
    }

    /// The provider kind of the destination.
    pub fn provider(self) -> ProviderKind {
        match self {
            CliKind::Claude => ProviderKind::ClaudeCli,
            CliKind::Gemini => ProviderKind::GeminiCli,
            CliKind::Codex => ProviderKind::CodexCli,
            CliKind::OpenCode => ProviderKind::OpenCodeCli,
            CliKind::Custom => ProviderKind::CustomCli,
        }
    }

    /// Variables of its own that it may inherit beside [`super::ENV_ALLOWLIST`].
    pub(super) fn own_env(self) -> &'static [&'static str] {
        match self {
            CliKind::Claude => &["CLAUDE_CONFIG_DIR"],
            // These get an isolated home instead (see `isolate`).
            CliKind::Gemini | CliKind::Codex | CliKind::OpenCode => &[],
            // The allowlist only: nothing is known about the program.
            CliKind::Custom => &[],
        }
    }
}
