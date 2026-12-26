//! Stable reason codes (stage 05 follow-up 8, docs/tutor.md "Reason codes"): every code
//! any variant returns is a row of the docs table, the rows are exactly the contract
//! list, no two variants of different meaning share a code, wrappers give the code of
//! what they wrap, and `Outcome` and `DraftOutcome` carry it in their JSON.

mod common;

#[path = "common/drafts.rs"]
mod drafts;

use std::collections::{BTreeMap, BTreeSet};

use atlas_core::model::Mode;
use atlas_tutor::adapters::{
    AdapterError, DraftOutcome, EventBody, Outcome, RunResult, TutorEvent,
};
use atlas_tutor::consent::{ConsentError, DestinationError, PrepareError};
use atlas_tutor::contract::validate;
use atlas_tutor::generate::{
    DraftOrigin, DraftProblem, GeneratedPack, GeneratedRecord, check_reply,
};
use atlas_tutor::local::LocalError;
use atlas_tutor::meter::{Cost, MeterRecord, OutcomeKind, Usage};
use atlas_tutor::policy::{Activity, Blocked};
use atlas_tutor::registry::{OverrideError, SkillId};
use atlas_tutor::slots::{Slot, SlotError};
use common::hint_ctx;
use drafts::{example, ohm_request};

/// The fixed list of the stage 05ui contract: run outcome, ask and prepare, probe, draft.
const CONTRACT: &[&str] = &[
    // run outcome
    "valid",
    "invalid_output",
    "refused",
    "cancelled",
    "cli_timeout",
    "timed_out_first_output",
    "timed_out_total",
    "consent_digest_mismatch",
    "consent_destination_changed",
    "consent_wrong_kind",
    "consent_repair_not_granted",
    "http_unauthorized",
    "http_not_found",
    "http_rate_limited",
    "http_server_error",
    "http_status",
    "redirect_refused",
    "network_unreachable",
    "malformed",
    "mismatched_id",
    "provider_error",
    "too_large",
    "spawn_failed",
    "cli_failed",
    "cli_not_installed",
    "cli_not_authenticated",
    "cli_rate_limited",
    "cli_model_unavailable",
    "cli_bad_args",
    "cli_sign_in_unseen",
    "tool_use",
    "missing_key",
    // ask and prepare
    "blocked_mode_tutor",
    "blocked_mode_hints",
    "blocked_assessment",
    "needs_model",
    "skill_off",
    "destination_bad_url",
    "destination_insecure_remote",
    "destination_not_loopback",
    "destination_relative_binary",
    "destination_bad_model",
    "destination_shell",
    "destination_bad_args",
    "override_invalid",
    "bad_request_id",
    "local_unavailable",
    "local_invalid",
    "request_invalid",
    // probe
    "ok",
    // draft
    "draft_invalid",
];

/// The `code` column of the table under `## Reason codes`.
fn documented() -> Vec<String> {
    let doc = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/tutor.md"))
        .expect("docs/tutor.md");
    let (_, section) = doc
        .split_once("\n## Reason codes")
        .expect("Reason codes section");
    let section = section.split("\n## ").next().unwrap();
    let mut rows = Vec::new();
    for line in section.lines() {
        let Some(row) = line.strip_prefix("| `") else {
            continue;
        };
        let (code, rest) = row.split_once("` |").expect("row `code` | meaning |");
        assert!(
            rest.trim().ends_with('|') && rest.trim().len() > 10,
            "{code}: a meaning"
        );
        rows.push(code.to_string());
    }
    rows
}

/// Every variant that has a meaning of its own, with a label, and what it returns.
/// Wrappers (a variant that only carries another error) are checked separately.
fn own_variants() -> Vec<(String, &'static str)> {
    let mut v: Vec<(String, &'static str)> = Vec::new();
    let mut add = |label: &str, code: &'static str| v.push((label.to_string(), code));
    for b in [
        Blocked::ModeForbidsTutor { mode: Mode::Exam },
        Blocked::ModeForbidsHints { mode: Mode::Solo },
        Blocked::AssessmentRunning,
    ] {
        add(&format!("Blocked::{b:?}"), b.code());
    }
    for d in [
        DestinationError::BadUrl,
        DestinationError::InsecureRemote,
        DestinationError::NotLoopback,
        DestinationError::RelativeBinary,
        DestinationError::BadModel,
        DestinationError::ShellProgram,
        DestinationError::BadArgs,
    ] {
        add(&format!("DestinationError::{d:?}"), d.code());
    }
    for c in [
        ConsentError::DigestMismatch,
        ConsentError::DestinationChanged,
        ConsentError::WrongKind,
        ConsentError::RepairNotGranted,
    ] {
        add(&format!("ConsentError::{c:?}"), c.code());
    }
    for p in [
        PrepareError::Override(OverrideError::Empty),
        PrepareError::Override(OverrideError::TooLong { max: 1 }),
        PrepareError::Override(OverrideError::ControlCharacter),
        PrepareError::OverrideSkill,
        PrepareError::BadRequestId,
        PrepareError::Context,
    ] {
        add(&format!("PrepareError::{p:?}"), p.code());
    }
    let invalid = validate(SkillId::Hint, "not json", &hint_ctx()).unwrap_err();
    for l in [
        LocalError::Unavailable { why: "x" },
        LocalError::Invalid(invalid.clone()),
    ] {
        add(&format!("LocalError::{}", l.code()), l.code());
    }
    add(
        "SlotError::Unbound",
        SlotError::Unbound { slot: Slot::Strong }.code(),
    );
    // One representative of each class of HTTP status.
    for status in [200, 301, 400, 401, 403, 404, 418, 429, 500, 502, 599] {
        let e = AdapterError::Status { status };
        add(&format!("AdapterError::Status({status})"), e.code());
    }
    for e in [
        AdapterError::Redirect,
        AdapterError::Network,
        AdapterError::Malformed { what: "x" },
        AdapterError::MismatchedId,
        AdapterError::ProviderError,
        AdapterError::TooLarge,
        AdapterError::Spawn,
        AdapterError::Exit { code: 2 },
        AdapterError::NotSignedIn,
        AdapterError::NotInstalled,
        AdapterError::CliRateLimited,
        AdapterError::CliModelUnavailable,
        AdapterError::CliBadArgs,
        AdapterError::ToolUse,
        AdapterError::MissingKey,
    ] {
        add(&format!("AdapterError::{e:?}"), e.code());
    }
    let output = atlas_tutor::local::run(SkillId::Hint, Activity::Task(Mode::Guided), &hint_ctx())
        .expect("local hint");
    for o in [
        Outcome::Valid { output },
        Outcome::Invalid { error: invalid },
        Outcome::Refused,
        Outcome::Cancelled,
        Outcome::TimedOut {
            limit: "first_output",
            cli: false,
        },
        Outcome::TimedOut {
            limit: "total",
            cli: false,
        },
        Outcome::TimedOut {
            limit: "total",
            cli: true,
        },
    ] {
        let label = match &o {
            Outcome::TimedOut { limit, cli: false } => format!("Outcome::TimedOut({limit})"),
            Outcome::TimedOut { cli: true, .. } => "Outcome::TimedOut(cli)".to_string(),
            other => format!("Outcome::{}", other.kind_name()),
        };
        add(&label, o.code());
    }
    add(
        "DraftOutcome::Invalid",
        DraftOutcome::Invalid {
            attempts: 3,
            problems: vec![DraftProblem {
                code: "prerequisite_cycle",
                path: String::new(),
            }],
        }
        .code(),
    );
    let pack = check_reply(&example(), false, &ohm_request()).expect("the docs example");
    let record = GeneratedRecord::new(
        &pack,
        DraftOrigin {
            prompt_version: "test".into(),
            provider: atlas_tutor::consent::ProviderKind::Ollama,
            model: "m".into(),
            request_id: "r".into(),
            attempts: 1,
            topic: "Ohm".into(),
        },
    );
    let accepted = DraftOutcome::Accepted {
        pack: Box::new(GeneratedPack {
            canonical_json: pack.canonical_json(),
            pack,
            record,
        }),
    };
    add("DraftOutcome::Accepted", accepted.code());
    v
}

/// A short stable name of an outcome variant, for labels.
trait KindName {
    fn kind_name(&self) -> &'static str;
}
impl KindName for Outcome {
    fn kind_name(&self) -> &'static str {
        match self {
            Outcome::Valid { .. } => "Valid",
            Outcome::Invalid { .. } => "Invalid",
            Outcome::Refused => "Refused",
            Outcome::Cancelled => "Cancelled",
            Outcome::TimedOut { .. } => "TimedOut",
            Outcome::ConsentRefused { .. } => "ConsentRefused",
            Outcome::Failed { .. } => "Failed",
        }
    }
}

#[test]
fn every_reason_code_is_documented_and_unambiguous() {
    // The docs rows are exactly the contract list, each once.
    let rows = documented();
    let unique: BTreeSet<&str> = rows.iter().map(String::as_str).collect();
    assert_eq!(unique.len(), rows.len(), "a code twice in the table");
    assert_eq!(
        unique,
        CONTRACT.iter().copied().collect::<BTreeSet<_>>(),
        "docs/tutor.md rows and the contract list differ"
    );
    assert_eq!(rows.len(), 51);

    // Every code a variant returns is a row, and is snake_case.
    let variants = own_variants();
    let mut by_code: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (label, code) in &variants {
        assert!(
            unique.contains(code),
            "{label} returns undocumented `{code}`"
        );
        assert!(
            !code.is_empty() && code.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
            "{code}"
        );
        by_code.entry(code).or_default().push(label);
    }
    // Codes that only the host or the probe produce are still in the table.
    for host_only in ["skill_off", "ok", "cli_sign_in_unseen"] {
        assert!(unique.contains(host_only));
        assert!(
            !by_code.contains_key(host_only),
            "{host_only} is produced by the host"
        );
    }

    // Sharing a code is deliberate and the same meaning, nothing else.
    let shared: BTreeMap<&str, usize> = by_code
        .iter()
        .filter(|(_, labels)| labels.len() > 1)
        .map(|(code, labels)| (*code, labels.len()))
        .collect();
    let allowed: BTreeMap<&str, Vec<&str>> = BTreeMap::from([
        // A validated output and an accepted draft: both "valid".
        ("valid", vec!["DraftOutcome::Accepted", "Outcome::Valid"]),
        // 401 and 403: the key is refused.
        (
            "http_unauthorized",
            vec!["AdapterError::Status(401)", "AdapterError::Status(403)"],
        ),
        // Every refused instruction override.
        (
            "override_invalid",
            vec![
                "PrepareError::Override(ControlCharacter)",
                "PrepareError::Override(Empty)",
                "PrepareError::Override(TooLong { max: 1 })",
                "PrepareError::OverrideSkill",
            ],
        ),
        // The classes of statuses.
        (
            "http_status",
            vec![
                "AdapterError::Status(200)",
                "AdapterError::Status(301)",
                "AdapterError::Status(400)",
                "AdapterError::Status(418)",
            ],
        ),
        (
            "http_server_error",
            vec![
                "AdapterError::Status(500)",
                "AdapterError::Status(502)",
                "AdapterError::Status(599)",
            ],
        ),
    ]);
    for (code, labels) in by_code.iter().filter(|(_, l)| l.len() > 1) {
        let mut got = labels.clone();
        got.sort_unstable();
        let mut want = allowed
            .get(code)
            .unwrap_or_else(|| panic!("`{code}` is shared by {labels:?} without being allowed"))
            .clone();
        want.sort_unstable();
        assert_eq!(got, want, "`{code}`");
    }
    assert_eq!(shared.len(), allowed.len(), "{shared:?}");
}

#[test]
fn http_statuses_fall_into_classes() {
    let code = |status| AdapterError::Status { status }.code();
    assert_eq!(code(401), "http_unauthorized");
    assert_eq!(code(403), "http_unauthorized");
    assert_eq!(code(404), "http_not_found");
    assert_eq!(code(429), "http_rate_limited");
    for s in [500, 502, 503, 504, 599] {
        assert_eq!(code(s), "http_server_error", "{s}");
    }
    for s in [
        400, 402, 405, 408, 409, 410, 413, 418, 422, 451, 301, 200, 600,
    ] {
        assert_eq!(code(s), "http_status", "{s}");
    }
}

#[test]
fn wrappers_give_the_code_of_what_they_wrap() {
    for b in [
        Blocked::ModeForbidsTutor { mode: Mode::Exam },
        Blocked::ModeForbidsHints { mode: Mode::Solo },
        Blocked::AssessmentRunning,
    ] {
        assert_eq!(PrepareError::from(b).code(), b.code());
        assert_eq!(LocalError::from(b).code(), b.code());
    }
    for d in [
        DestinationError::BadUrl,
        DestinationError::InsecureRemote,
        DestinationError::NotLoopback,
        DestinationError::RelativeBinary,
        DestinationError::BadModel,
        DestinationError::ShellProgram,
        DestinationError::BadArgs,
    ] {
        assert_eq!(PrepareError::from(d.clone()).code(), d.code());
        assert_eq!(SlotError::from(d.clone()).code(), d.code());
    }
    for c in [
        ConsentError::DigestMismatch,
        ConsentError::DestinationChanged,
        ConsentError::WrongKind,
        ConsentError::RepairNotGranted,
    ] {
        assert_eq!(
            Outcome::ConsentRefused { error: c.clone() }.code(),
            c.code()
        );
    }
    for e in [AdapterError::Network, AdapterError::Status { status: 503 }] {
        assert_eq!(Outcome::Failed { error: e.clone() }.code(), e.code());
    }
    // A stopped draft gives the stopping reason's code.
    let stopped = DraftOutcome::Stopped {
        attempt: 2,
        reason: Box::new(Outcome::TimedOut {
            limit: "total",
            cli: false,
        }),
    };
    assert_eq!(stopped.code(), "timed_out_total");
    // The authorization of a real request gives the same codes.
    assert_eq!(
        atlas_tutor::policy::authorize(SkillId::Hint, Activity::Assessment)
            .unwrap_err()
            .code(),
        "blocked_assessment"
    );
    assert_eq!(
        atlas_tutor::local::run(SkillId::Lesson, Activity::Browsing, &hint_ctx())
            .unwrap_err()
            .code(),
        "local_unavailable"
    );
}

#[test]
fn outcome_json_carries_the_code_next_to_the_existing_fields() {
    let failed = Outcome::Failed {
        error: AdapterError::Status { status: 401 },
    };
    let j = serde_json::to_value(&failed).unwrap();
    assert_eq!(j["outcome"], "failed");
    assert_eq!(j["error"]["reason"], "status");
    assert_eq!(j["error"]["status"], 401);
    assert_eq!(j["code"], "http_unauthorized");
    let timed = serde_json::to_value(Outcome::TimedOut {
        limit: "first_output",
        cli: false,
    })
    .unwrap();
    assert_eq!(timed["limit"], "first_output");
    assert_eq!(timed["code"], "timed_out_first_output");
    let consent = serde_json::to_value(Outcome::ConsentRefused {
        error: ConsentError::DestinationChanged,
    })
    .unwrap();
    assert_eq!(consent["outcome"], "consent_refused");
    assert_eq!(consent["error"]["reason"], "destination_changed");
    assert_eq!(consent["code"], "consent_destination_changed");
    let cancelled = serde_json::to_value(Outcome::Cancelled).unwrap();
    assert_eq!(cancelled["outcome"], "cancelled");
    assert_eq!(cancelled["code"], "cancelled");
    let output =
        atlas_tutor::local::run(SkillId::Hint, Activity::Task(Mode::Guided), &hint_ctx()).unwrap();
    let valid = serde_json::to_value(Outcome::Valid { output }).unwrap();
    assert_eq!(valid["outcome"], "valid");
    assert_eq!(valid["code"], "valid");
    assert!(valid["output"].is_object());

    // The terminal event and the run result carry it.
    let event = TutorEvent {
        request_id: "r".into(),
        seq: 3,
        body: EventBody::Done {
            outcome: Box::new(failed.clone()),
        },
    };
    let j = serde_json::to_value(&event).unwrap();
    assert_eq!(j["body"]["kind"], "done");
    assert_eq!(j["body"]["outcome"]["code"], "http_unauthorized");
    let result = RunResult {
        outcome: failed,
        record: MeterRecord {
            request_id: "r".into(),
            skill: SkillId::Hint,
            provider: atlas_tutor::consent::ProviderKind::Anthropic,
            model: "m".into(),
            outcome: OutcomeKind::Failed,
            duration_ms: 1,
            usage: Usage::default(),
            cost: Cost::None,
        },
    };
    let j = serde_json::to_value(&result).unwrap();
    assert_eq!(j["outcome"]["code"], "http_unauthorized");
    assert_eq!(j["record"]["outcome"], "failed");
}

#[test]
fn draft_outcome_json_carries_the_code() {
    let req = ohm_request();
    let pack = check_reply(&example(), false, &req).unwrap();
    let record = GeneratedRecord::new(
        &pack,
        DraftOrigin {
            prompt_version: "test".into(),
            provider: atlas_tutor::consent::ProviderKind::Ollama,
            model: "m".into(),
            request_id: "r".into(),
            attempts: 1,
            topic: "Ohm".into(),
        },
    );
    let accepted = DraftOutcome::Accepted {
        pack: Box::new(GeneratedPack {
            canonical_json: pack.canonical_json(),
            pack,
            record,
        }),
    };
    let j = serde_json::to_value(&accepted).unwrap();
    assert_eq!(j["outcome"], "accepted");
    assert_eq!(j["code"], "valid");
    assert!(j["pack"].is_object());

    let invalid = DraftOutcome::Invalid {
        attempts: 3,
        problems: vec![DraftProblem {
            code: "prerequisite_cycle",
            path: "/tasks/0/requires".into(),
        }],
    };
    let j = serde_json::to_value(&invalid).unwrap();
    assert_eq!(j["outcome"], "invalid");
    assert_eq!(j["attempts"], 3);
    assert_eq!(j["problems"][0]["code"], "prerequisite_cycle");
    assert_eq!(j["code"], "draft_invalid");

    let stopped = DraftOutcome::Stopped {
        attempt: 1,
        reason: Box::new(Outcome::Failed {
            error: AdapterError::Status { status: 429 },
        }),
    };
    let j = serde_json::to_value(&stopped).unwrap();
    assert_eq!(j["outcome"], "stopped");
    assert_eq!(j["attempt"], 1);
    assert_eq!(j["reason"]["outcome"], "failed");
    assert_eq!(j["reason"]["code"], "http_rate_limited");
    assert_eq!(j["code"], "http_rate_limited");
}
