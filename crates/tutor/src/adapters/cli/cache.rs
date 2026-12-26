//! How long the provider keeps the text of a Claude Code run in its prompt cache.
//!
//! On a subscription the program writes for one hour, at twice the price of plain input
//! (five minutes: 1.25 times). A later run reads back our system text and never the user
//! text, whose cache mark stands behind the program's own environment text (measured
//! 2026-12-24, Claude Code 2.1.354). So an hour pays only for a chat whose user text is
//! still short beside its system text.

use super::CliKind;
use crate::consent::ApprovedRequest;

/// Takes precedence over the program's settings (code.claude.com/docs/en/prompt-caching).
const LIFE: (&str, &str) = ("CLAUDE_CODE_PROMPT_CACHE_TTL", "5m");

/// The longest user text of a chat turn, in characters, that keeps the hour. About 3,100
/// tokens of Russian, where the dearer write of the user text outweighs the system text
/// (some 1,900 tokens) being read again after a pause of over five minutes.
const HOUR_CHAT_CHARS: usize = 6000;

/// The variable for this request; nothing keeps the program's own choice. It changes no
/// text that is sent.
pub(super) fn life(kind: CliKind, req: &ApprovedRequest) -> Option<(&'static str, &'static str)> {
    let short = five_minutes(req.kind().is_free_text(), &req.payload().user);
    (kind == CliKind::Claude && short).then_some(LIFE)
}

fn five_minutes(chat: bool, user: &str) -> bool {
    !chat || user.chars().nth(HOUR_CHAT_CHARS).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_short_chat_keeps_the_hour() {
        // Characters, not bytes: Russian takes two bytes each.
        let limit = "я".repeat(HOUR_CHAT_CHARS);
        for user in ["", "Почему?", &limit] {
            assert!(!five_minutes(true, user));
            assert!(five_minutes(false, user));
        }
        assert!(five_minutes(true, &(limit + "я")));
    }
}
