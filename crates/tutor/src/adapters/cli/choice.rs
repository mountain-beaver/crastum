//! The model and effort of a run: the arguments that ask for them, the room a long thought
//! needs, and the model the program says it runs.

use serde_json::Value;

use super::CliKind;
use crate::adapters::{Collector, wire_cap};
use crate::consent::{Destination, Effort};

/// Raw stdout accepted for this destination.
pub(super) fn stdout_cap(dest: &Destination) -> usize {
    wire_cap(dest)
}

/// Adds the model and the effort of `dest`; nothing for the program's own defaults.
pub(super) fn push_args(kind: CliKind, dest: &Destination, args: &mut Vec<String>) {
    if !dest.model.is_empty() {
        let flag = if kind == CliKind::Codex {
            "-m"
        } else {
            "--model"
        };
        args.extend([flag.into(), dest.model.clone()]);
    }
    // The level is one of a fixed set of words, never text of the profile. Gemini CLI has
    // no switch for it.
    if let Some(effort) = dest.effort.map(Effort::as_str) {
        match kind {
            CliKind::Claude => args.extend(["--effort".into(), effort.into()]),
            CliKind::Codex => {
                args.extend(["-c".into(), format!("model_reasoning_effort=\"{effort}\"")])
            }
            CliKind::Gemini | CliKind::OpenCode | CliKind::Custom => {}
        }
    }
}

/// A `system` (Claude Code) or `init` (Gemini CLI) event: records the model name only;
/// startup events do not satisfy the first-output timeout.
pub(super) fn started(v: &Value, out: &mut Collector<'_>) {
    // Claude Code has other `system` events; Gemini's `init` has no subtype.
    let start = v
        .get("subtype")
        .and_then(Value::as_str)
        .is_none_or(|s| s == "init");
    if start && let Some(model) = v.get("model").and_then(Value::as_str) {
        out.report_model(model);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;

    use super::super::{Parsed, take_line};
    use super::*;
    use crate::adapters::{
        MAX_REPORTED_MODEL_BYTES, StreamPiece, WIRE_CAP_BYTES, reported_model_id,
    };
    use crate::consent::ProviderKind;
    use serde_json::json;

    fn args(kind: CliKind, model: &str, effort: Option<Effort>) -> Vec<String> {
        let dest = Destination {
            provider: kind.provider(),
            endpoint: "/usr/bin/x".into(),
            model: model.into(),
            args: Vec::new(),
            effort,
        };
        let mut a = Vec::new();
        push_args(kind, &dest, &mut a);
        a
    }

    #[test]
    fn each_program_is_asked_for_its_model_and_effort_and_nothing_by_default() {
        for kind in [CliKind::Claude, CliKind::Gemini, CliKind::Codex] {
            assert!(args(kind, "", None).is_empty(), "{kind:?}");
        }
        let high = Some(Effort::High);
        assert_eq!(args(CliKind::Claude, "opus", None), ["--model", "opus"]);
        assert_eq!(
            args(CliKind::Claude, "opus", high),
            ["--model", "opus", "--effort", "high"]
        );
        assert_eq!(
            args(CliKind::Claude, "", Some(Effort::Max)),
            ["--effort", "max"]
        );
        assert_eq!(args(CliKind::Codex, "gpt-6-sol", None), ["-m", "gpt-6-sol"]);
        assert_eq!(
            args(CliKind::Codex, "", Some(Effort::Xhigh)),
            ["-c", "model_reasoning_effort=\"xhigh\""]
        );
        assert_eq!(args(CliKind::Gemini, "g", high), ["--model", "g"]);
    }

    #[test]
    fn a_long_thought_gets_more_room_for_its_events() {
        let dest = |effort| Destination {
            provider: ProviderKind::ClaudeCli,
            endpoint: "/usr/bin/x".into(),
            model: String::new(),
            args: Vec::new(),
            effort,
        };
        for effort in [None, Some(Effort::Low), Some(Effort::Medium)] {
            assert_eq!(stdout_cap(&dest(effort)), WIRE_CAP_BYTES);
        }
        for effort in [Effort::High, Effort::Xhigh, Effort::Max] {
            assert!(stdout_cap(&dest(Some(effort))) > WIRE_CAP_BYTES);
        }
    }

    /// The model reported after these output lines.
    fn reported(kind: CliKind, lines: &[Value]) -> Option<String> {
        let mut sink = |_: StreamPiece<'_>| {};
        let mut out = Collector::new(1024, Arc::new(AtomicBool::new(false)), &mut sink);
        let mut parsed = Parsed::default();
        for line in lines {
            take_line(kind, true, &line.to_string(), &mut parsed, &mut out).unwrap();
        }
        out.model().map(str::to_owned)
    }

    #[test]
    fn the_start_of_a_run_names_its_model() {
        let init = json!({"type": "system", "subtype": "init", "model": "claude-opus-5-6[1m]"});
        let hook = json!({"type": "system", "subtype": "hook_started", "model": "other"});
        assert_eq!(
            reported(CliKind::Claude, &[hook.clone(), init, hook]).as_deref(),
            Some("claude-opus-5-6[1m]")
        );
        let gemini = json!({"type": "init", "model": "gemini-3-pro"});
        assert_eq!(
            reported(CliKind::Gemini, &[gemini]).as_deref(),
            Some("gemini-3-pro")
        );
        let none = json!({"type": "system", "subtype": "init"});
        assert_eq!(reported(CliKind::Claude, &[none]), None);
    }

    #[test]
    fn a_hostile_model_name_is_dropped() {
        for bad in [
            json!(""),
            json!(7),
            json!(null),
            json!("-p"),
            json!("opus\nrm -rf"),
            json!("opus 5"),
            json!("<b>opus</b>"),
            json!("opus\u{202e}5"),
            json!("opus\u{0}"),
            json!("клод"),
            json!("m".repeat(MAX_REPORTED_MODEL_BYTES + 1)),
        ] {
            let init = json!({"type": "system", "subtype": "init", "model": bad});
            assert_eq!(reported(CliKind::Claude, &[init]), None, "{bad}");
        }
        let longest = "m".repeat(MAX_REPORTED_MODEL_BYTES);
        assert_eq!(reported_model_id(&longest), Some(longest.as_str()));
    }
}
