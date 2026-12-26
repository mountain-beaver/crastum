//! What Claude Code says about the tokens of a reply.

use serde_json::Value;

use crate::meter::Usage;

/// A `usage` object of Claude Code.
pub(super) fn read(v: Option<&Value>) -> Usage {
    let n = |key: &str| v.and_then(|v| v.get(key)).and_then(Value::as_u64);
    Usage {
        input_tokens: n("input_tokens"),
        output_tokens: n("output_tokens"),
        cache_read_tokens: n("cache_read_input_tokens"),
        cache_write_tokens: n("cache_creation_input_tokens"),
    }
}

/// The input is counted when the reply starts, so a stopped reply has its cost too. The
/// output at that moment is no figure of the reply.
pub(super) fn at_start(event: &Value) -> Option<Usage> {
    (event.get("type").and_then(Value::as_str) == Some("message_start")).then(|| Usage {
        output_tokens: None,
        ..read(event.pointer("/message/usage"))
    })
}
