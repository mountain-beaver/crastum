//! Learner-facing reason codes (docs/tutor.md, "Reason codes"). The codes come from the
//! `code()` methods of atlas-tutor; this module only names the conversions the host uses
//! and adds the outcome JSON with its `code`.

use atlas_tutor::adapters::{DraftOutcome, Outcome};
use atlas_tutor::consent::{ConsentError, DestinationError, PrepareError, ProviderKind};
use atlas_tutor::local::LocalError;
use atlas_tutor::policy::Blocked;
use serde_json::Value;

/// Code of a run outcome.
pub fn outcome(o: &Outcome) -> &'static str {
    o.code()
}

/// Code of a consent refusal.
pub fn consent(e: &ConsentError) -> &'static str {
    e.code()
}

/// Code of a mode or assessment block.
pub fn blocked(b: &Blocked) -> &'static str {
    b.code()
}

/// Code of a refused destination.
pub fn destination(e: &DestinationError) -> &'static str {
    e.code()
}

/// Code of a refused preparation.
pub fn prepare(e: &PrepareError) -> &'static str {
    e.code()
}

/// Code of a local tutor refusal.
pub fn local(e: &LocalError) -> &'static str {
    e.code()
}

/// Code of a finished pack draft.
pub fn draft(o: &DraftOutcome) -> &'static str {
    o.code()
}

/// What the learner runs in a terminal to sign in to a CLI, shown with
/// `cli_not_authenticated`. A custom CLI has no command Crastum knows.
pub fn sign_in_command(kind: ProviderKind) -> Option<&'static str> {
    match kind {
        ProviderKind::ClaudeCli => Some("claude auth login"),
        ProviderKind::CodexCli => Some("codex login"),
        ProviderKind::GeminiCli => Some("gemini"),
        ProviderKind::Anthropic
        | ProviderKind::OpenAiCompatible
        | ProviderKind::Ollama
        // A new sign-in goes to a place Crastum does not read (`cli_sign_in_unseen`).
        | ProviderKind::OpenCodeCli
        | ProviderKind::CustomCli => None,
    }
}

/// An `Outcome` as JSON (atlas-tutor serializes its `code` next to the fields).
pub fn outcome_json(o: &Outcome) -> Value {
    serde_json::to_value(o).unwrap_or(Value::Null)
}
