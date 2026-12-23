//! Reference contracts that apply to the core: `port.json` (wire messages, receipt and
//! conflict), `skill-examples.json` (solid proposal bounds and geometry) and the exam
//! invariant of `001.sql`, all through the typed Rust model.

use atlas_core::model::{AttemptId, ClientEventId, Mode, RequestId, SessionId, TaskId, UtcMillis};
use atlas_core::pack::Pack;
use atlas_core::port::{
    AttemptCommitted, ErrorCode, ErrorEnvelope, Request, Response, WireError, decode_request,
    decode_response, encode,
};
use atlas_core::scene::solid::{SolidProposal, invalid_fields, measure};
use atlas_core::session::{Session, SessionError};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const PACK: &str = include_str!("../../../reference/contracts/parabola.json");
const PORT: &str = include_str!("../../../reference/contracts/port.json");
const SKILL: &str = include_str!("../../../reference/contracts/skill-examples.json");

fn port() -> Value {
    serde_json::from_str(PORT).expect("port.json is JSON")
}

#[test]
fn port_examples_decode_and_round_trip_exactly() {
    let p = port();
    let request = decode_request(&p["request"].to_string()).expect("request decodes");
    assert!(matches!(request, Request::AttemptSubmit(_)));
    let back: Value = serde_json::from_str(&encode(&request)).expect("json");
    assert_eq!(back, p["request"]);
    for key in ["receipt", "conflict"] {
        let r = decode_response(&p[key].to_string()).expect("response decodes");
        let back: Value = serde_json::from_str(&encode(&r)).expect("json");
        assert_eq!(back, p[key], "{key}");
    }
}

#[test]
fn port_receipt_and_conflict_come_from_the_core() {
    let p = port();
    let pack = Pack::parse(PACK).expect("valid pack");
    let Request::AttemptSubmit(submit) =
        decode_request(&p["request"].to_string()).expect("decodes")
    else {
        panic!("expected attempt_submit");
    };
    let mut session = Session::begin(
        SessionId::new("s3").expect("id"),
        &pack,
        &TaskId::new("shift").expect("id"),
        Mode::Guided,
        7,
    )
    .expect("session");
    assert_eq!(&submit.session_id, session.id());
    let attempt_id = AttemptId::new("a11").expect("id");
    let first = session
        .submit(
            submit.client_event.clone(),
            submit.answer.clone(),
            attempt_id.clone(),
            UtcMillis(1),
        )
        .expect("commits");
    assert!(!first.replayed);
    let solved: BTreeSet<TaskId> = [session.task_id().clone()].into();
    let next = pack.next_task(session.task_id(), &solved).cloned();
    let receipt = Response::AttemptCommitted(AttemptCommitted::from_receipt(
        submit.request_id.clone(),
        &first.receipt,
        next,
    ));
    assert_eq!(serde_json::to_value(&receipt).expect("ser"), p["receipt"]);

    // Identical replay: same receipt, nothing new recorded.
    let again = session
        .submit(
            submit.client_event.clone(),
            submit.answer.clone(),
            AttemptId::new("a12").expect("id"),
            UtcMillis(2),
        )
        .expect("replay");
    assert!(again.replayed);
    assert_eq!(again.receipt, first.receipt);
    assert_eq!(session.attempts().len(), 1);

    // Same event, different answer: conflict, exactly as in port.json.
    let changed: atlas_core::answer::Answer =
        serde_json::from_value(json!({"kind": "vertex_form", "values": [2, 2, 0]}))
            .expect("answer");
    let err = session
        .submit(
            submit.client_event.clone(),
            changed,
            AttemptId::new("a13").expect("id"),
            UtcMillis(3),
        )
        .expect_err("conflict");
    assert_eq!(
        err,
        SessionError::Conflict {
            event: ClientEventId::new("e14").expect("id")
        }
    );
    let envelope = Response::Error(ErrorEnvelope::from_session(
        RequestId::new("r8").expect("id"),
        &err,
    ));
    assert_eq!(serde_json::to_value(&envelope).expect("ser"), p["conflict"]);
    assert_eq!(session.attempts().len(), 1);
}

#[test]
fn wire_decoding_refuses_versions_unknown_fields_and_oversize() {
    let p = port();
    let mut v2 = p["request"].clone();
    v2["v"] = json!(2);
    assert_eq!(
        decode_request(&v2.to_string()),
        Err(WireError::UnsupportedVersion)
    );
    let mut no_v = p["request"].clone();
    no_v.as_object_mut().expect("object").remove("v");
    assert_eq!(
        decode_request(&no_v.to_string()),
        Err(WireError::UnsupportedVersion)
    );
    assert_eq!(
        WireError::UnsupportedVersion.envelope(None).code,
        ErrorCode::UnsupportedVersion
    );
    let mut extra = p["request"].clone();
    extra["path"] = json!("/etc/passwd");
    assert!(matches!(
        decode_request(&extra.to_string()),
        Err(WireError::Invalid(_))
    ));
    let mut bad_kind = p["request"].clone();
    bad_kind["kind"] = json!("shell_exec");
    assert!(matches!(
        decode_request(&bad_kind.to_string()),
        Err(WireError::Invalid(_))
    ));
    let mut bad_answer = p["request"].clone();
    bad_answer["answer"]["values"] = json!([9, 2, -1]);
    assert!(matches!(
        decode_request(&bad_answer.to_string()),
        Err(WireError::Invalid(_))
    ));
    let huge = format!("{{\"v\":1,\"pad\":\"{}\"}}", "x".repeat(70 * 1024));
    assert!(matches!(decode_request(&huge), Err(WireError::Invalid(_))));
    let envelope = WireError::Invalid("detail".into()).envelope(None);
    assert!(
        !envelope.message.contains("detail"),
        "no internal detail in the message"
    );
}

#[test]
fn skill_example_bounds_and_geometry() {
    let s: Value = serde_json::from_str(SKILL).expect("json");
    let accepted: SolidProposal =
        serde_json::from_value(s["accepted"].clone()).expect("accepted parses");
    let m = measure(&accepted.payload).expect("in bounds");
    assert_eq!(
        m.volume_in_pi_cm3,
        s["expected"]["volume_in_pi_cm3"].as_f64().expect("num")
    );
    assert_eq!(
        m.slice_radius_cm,
        s["expected"]["slice_radius_cm"].as_f64().expect("num")
    );
    assert_eq!(
        m.slice_area_in_pi_cm2,
        s["expected"]["slice_area_in_pi_cm2"].as_f64().expect("num")
    );

    let rejected: SolidProposal =
        serde_json::from_value(s["rejected"].clone()).expect("shape is valid");
    let want: Vec<&str> = s["reject_fields"]
        .as_array()
        .expect("array")
        .iter()
        .map(|f| f.as_str().expect("str"))
        .collect();
    assert_eq!(invalid_fields(&rejected.payload), want);
    assert_eq!(measure(&rejected.payload), Err(want));

    let mut unknown = s["accepted"].clone();
    unknown["payload"]["shader"] = json!("void main(){}");
    assert!(
        serde_json::from_value::<SolidProposal>(unknown).is_err(),
        "unknown keys denied"
    );
    let mut wrong_type = s["accepted"].clone();
    wrong_type["type"] = json!("plot");
    assert!(serde_json::from_value::<SolidProposal>(wrong_type).is_err());
}

#[test]
fn exam_attempts_never_carry_hints_as_in_001_sql() {
    // 001.sql: CHECK(mode != 'exam' OR hints = 0). The core enforces it before storage.
    let pack = Pack::parse(PACK).expect("valid pack");
    for task in pack.tasks() {
        let mut s = Session::begin(
            SessionId::new("x").expect("id"),
            &pack,
            &task.id,
            Mode::Exam,
            1,
        )
        .expect("session");
        assert!(
            s.hint(ClientEventId::new("h").expect("id"), UtcMillis(0), false)
                .is_err()
        );
        let answer = atlas_core::answer::Answer::Scene(task.goal().expect("scene goal").clone());
        s.submit(
            ClientEventId::new("e").expect("id"),
            answer,
            AttemptId::new("a").expect("id"),
            UtcMillis(1),
        )
        .expect("commits");
        let a = &s.attempts()[0];
        assert_eq!((a.hints, a.correct), (0, true));
        assert_eq!(serde_json::to_value(a.mode).expect("ser"), json!("exam"));
    }
}

// Review 01 (ux #2): plan and assessment errors keep an actionable, safe message.
#[test]
fn error_envelopes_are_specific_and_safe() {
    use atlas_core::answer::AnswerError;
    use atlas_core::assessment::AssessmentError;
    use atlas_core::plan::PlanError;
    let r = || RequestId::new("r1").expect("id");
    let constraint = ErrorEnvelope::from_plan(r(), &PlanError::Constraint { field: "weeks" });
    assert!(
        constraint.message.contains("days per week"),
        "{}",
        constraint.message
    );
    let mismatch = AnswerError::KindMismatch {
        expected: "numeric",
        found: "choice",
    };
    let answer =
        ErrorEnvelope::from_assessment(r(), &AssessmentError::InvalidAnswer { error: mismatch });
    assert_eq!(answer.message, "This answer does not fit the question.");
    let locked = ErrorEnvelope::from_assessment(r(), &AssessmentError::HelpLocked);
    assert_eq!(locked.code, ErrorCode::Unavailable);
    // The typed error is what a view localizes; it serializes with a stable reason tag.
    let typed = serde_json::to_value(PlanError::Constraint { field: "weeks" }).expect("ser");
    assert_eq!(typed, json!({"reason": "constraint", "field": "weeks"}));
}

/// Review 01b, U3: an expression answer that cannot be read reaches the wire with a
/// structured detail (code and position), so a view can point at where it failed.
#[test]
fn expression_errors_carry_a_structured_detail_on_the_wire() {
    use atlas_core::answer::Answer;
    use atlas_core::port::ErrorDetail;
    let pack = Pack::parse(include_str!("../../../packs/parabola.json")).expect("pack");
    let task = TaskId::new("write-shifted").expect("id");
    let mut s = Session::begin(
        SessionId::new("s-u3").expect("id"),
        &pack,
        &task,
        Mode::Guided,
        7,
    )
    .expect("begin");
    let err = s
        .submit(
            ClientEventId::new("e-u3").expect("id"),
            Answer::Expression {
                text: "(x - 2)^2 -".into(),
            },
            AttemptId::new("a-u3").expect("id"),
            UtcMillis(1),
        )
        .expect_err("an unreadable expression is an error, not a wrong answer");
    assert!(s.attempts().is_empty(), "nothing was recorded");
    let envelope = ErrorEnvelope::from_session(RequestId::new("r-u3").expect("id"), &err);
    assert_eq!(envelope.code, ErrorCode::Invalid);
    let Some(ErrorDetail::Expression { code, at, .. }) = &envelope.detail else {
        panic!("no expression detail: {envelope:?}");
    };
    assert_eq!(code, "expr_syntax");
    assert_eq!(
        *at,
        Some(11),
        "points at the end, where an operand is missing"
    );
    // The detail survives the wire and never names the key.
    let wire = encode(&Response::Error(envelope.clone()));
    assert!(!wire.contains("(x - 2)^2 - 1"), "{wire}");
    let back = decode_response(&wire).expect("decodes");
    assert_eq!(back, Response::Error(envelope));
    // An unknown name reports the name (the learner's own text, shortened) and where it is.
    let unknown = s
        .submit(
            ClientEventId::new("e-u3b").expect("id"),
            Answer::Expression {
                text: "y + 1".into(),
            },
            AttemptId::new("a-u3b").expect("id"),
            UtcMillis(2),
        )
        .expect_err("unknown name");
    assert_eq!(
        ErrorDetail::from_session(&unknown),
        Some(ErrorDetail::Expression {
            code: "expr_unknown_name".into(),
            at: Some(0),
            expected: None,
            token: Some("y".into()),
        })
    );
    // Errors without a position have no detail; other answer errors have none at all.
    let plain = ErrorEnvelope::from_session(
        RequestId::new("r-u3c").expect("id"),
        &SessionError::AlreadySolved,
    );
    assert_eq!(plain.detail, None);
    assert!(!encode(&Response::Error(plain)).contains("detail"));
}
