//! Per-skill contract tests (reference ROADMAP 05): for each of the twenty skills a valid
//! output is accepted, an invalid output is refused with its rule, the handler can be
//! unavailable without a crash or a silent switch, and an exam (or solo, review, a running
//! assessment) blocks it before any context or model is used.

use atlas_core::model::Mode;
use atlas_tutor::consent::{Destination, Limits, PrepareError, ProviderKind, prepare};
use atlas_tutor::context::*;
use atlas_tutor::contract::{ContractError, Verification, validate};
use atlas_tutor::local::{self, LocalError, LocalSupport, local_support};
use atlas_tutor::policy::{Activity, Blocked};
use atlas_tutor::registry::{OutputType, Registry, SkillId, output_of};
use atlas_tutor::slots::{ModelSlots, SlotError};
use serde_json::{Value, json};

fn ctx() -> SkillContext {
    let data: ContextData = serde_json::from_value(json!({
        "question": "Where is the lowest point of y = (x - 2)^2?",
        "locale": "de",
        "references": ["task-1", "src-1"],
        "scene": {"kind": "vertex_form", "values": [2, 2, 0]},
        "solid": {"kind": "cone", "radius_cm": 2, "height_cm": 3, "slice_fraction": 0.5,
                  "camera": {"yaw": 0.4, "pitch": 0.36}, "fallback": "table"},
        "prerequisites": ["coords", "angles", "radians"],
        "attempts": [
            {"id": "a1", "prerequisite": "coords", "correct": true},
            {"id": "a2", "prerequisite": "angles", "correct": false}
        ],
        "steps": ["(x - 2)^2 at x = -2", "= 16", "so the vertex is at -2"],
        "hints_shown": 1,
        "attempted": true,
        "learner_text": "Multiplying by -1 flips each height across the axis. The vertex stays put.",
        "criteria": ["mechanism", "example"],
        "goal": "Read sensor amplitude and frequency",
        "constraints": {"days_per_week": 4, "minutes_per_session": 30, "weeks": 4},
        "plan_nodes": [
            {"id": "coords", "minutes": 60, "completed": true},
            {"id": "height", "requires": ["coords"], "minutes": 90},
            {"id": "periods", "requires": ["height"], "minutes": 100}
        ],
        "plan_rev": 3,
        "templates": [
            {"id": "t-coords", "skill": "coords"},
            {"id": "t-height", "skill": "height"},
            {"id": "t-period", "skill": "periods"},
            {"id": "t-transfer", "skill": "periods", "transfer": true}
        ],
        "history": ["t-coords"],
        "objectives": ["height", "periods"],
        "due": ["height", "periods", "coords"],
        "available_minutes": 20,
        "excerpts": [{"id": "src-1", "title": "Handout", "page_from": 2, "page_to": 3,
                      "text": "The volume of a cylinder is V = πr²h. Use r = 2 and h = 5."}],
        "material": "Double the radius and the base area grows four times. A tank of radius 1 m and height 3 m holds 3π m³.",
        "duration_ms": 9000,
        "draft": "A cone holds pi r^2 h."
    }))
    .expect("context fixture");
    SkillContext {
        data,
        hidden: Hidden {
            answers: vec!["(2, 0)".into()],
            step_verified: vec![true, true, false],
            core_issues: vec![CoreIssue {
                code: "table_mismatch".into(),
                severity: Severity::Critical,
            }],
        },
    }
}

fn wrap(skill: SkillId, payload: Value) -> String {
    json!({"type": output_of(skill).as_str(), "payload": payload, "references": ["task-1"]})
        .to_string()
}

/// A valid payload and an invalid one with the rule it breaks.
fn cases(skill: SkillId) -> (Value, Value, &'static str) {
    let examples: Value = serde_json::from_str(include_str!(
        "../../../reference/contracts/skill-examples.json"
    ))
    .unwrap();
    match skill {
        SkillId::Diagnose => (
            json!({"evidence": [{"prerequisite": "coords", "attempt": "a1", "status": "known"},
                                {"prerequisite": "angles", "attempt": "a2", "status": "gap"}],
                   "unknown": ["radians"], "prerequisites": ["coords", "angles", "radians"]}),
            // The model marks a wrong attempt as known: refused.
            json!({"evidence": [{"prerequisite": "coords", "attempt": "a1", "status": "known"},
                                {"prerequisite": "angles", "attempt": "a2", "status": "known"}],
                   "unknown": ["radians"], "prerequisites": ["coords", "angles", "radians"]}),
            "mismatch",
        ),
        SkillId::Curriculum => {
            let nodes = json!([
                {"id": "coords", "prerequisites": [], "objective": "Read coordinates.", "minutes": 60, "template": "t-coords", "exit_check": "Mark (0, 1)."},
                {"id": "height", "prerequisites": ["coords"], "objective": "Track height.", "minutes": 90, "template": "t-height", "exit_check": "Height at 90 degrees."},
                {"id": "periods", "prerequisites": ["height"], "objective": "Measure periods.", "minutes": 100, "template": "t-period", "exit_check": "Report 2 Hz."}
            ]);
            (
                json!({"goal": "Interpret a sensor signal.", "nodes": nodes, "planned_minutes": 250, "reserve_minutes": 72, "final_test": "A new sensor peaks every 0.5 s."}),
                json!({"goal": "Interpret a sensor signal.", "nodes": nodes, "planned_minutes": 250, "reserve_minutes": 60, "final_test": "A new sensor peaks every 0.5 s."}),
                "mismatch",
            )
        }
        SkillId::Lesson => (
            json!({"objective": "Find the height at 270 degrees.", "prediction": "Predict the top height.", "worked_example": "At 90 degrees the point is at the top, height 1.", "practice": ["At 180 degrees?"], "exit_check": "At 270 degrees, without the diagram."}),
            json!({"objective": "<script>alert(1)</script>", "prediction": "p", "worked_example": "w", "practice": ["x"], "exit_check": "e"}),
            "forbidden",
        ),
        SkillId::Adapt => (
            json!({"base_version": 3, "changes": [{"op": "add", "node": "signs", "minutes": 20}, {"op": "remove", "node": "periods", "minutes": 100}], "reasons": ["Signs cause trouble.", "Periods move to next week."], "minutes_delta": -80}),
            json!({"base_version": 3, "changes": [{"op": "remove", "node": "coords", "minutes": 60}], "reasons": ["Done already."], "minutes_delta": -60}),
            "rule",
        ),
        SkillId::Question => (
            json!({"question": "If x = h, what number do you square?"}),
            json!({"question": "The vertex is (2, 0). Do you see why?"}),
            "reveals_answer",
        ),
        SkillId::Misconception => (
            json!({"first_mismatch": 3, "evidence": "At -2 the square is 16, not zero.", "next_step": "Where does the expression in parentheses vanish?"}),
            json!({"first_mismatch": 2, "evidence": "Step two is wrong.", "next_step": "Fix it."}),
            "mismatch",
        ),
        SkillId::Hint => (
            json!({"level": "principle", "text": "A square is never negative."}),
            json!({"level": "example", "text": "Try y = (x - 1)^2."}),
            "mismatch",
        ),
        SkillId::Teachback => (
            json!({"criteria": [{"id": "mechanism", "met": true, "quote": 0}, {"id": "example", "met": false, "quote": 1}],
                   "quotes": ["Multiplying by -1 flips each height across the axis.", "The vertex stays put."],
                   "follow_up": "Explain why the vertex stays put for y = -x^2."}),
            json!({"criteria": [{"id": "mechanism", "met": true, "quote": 0}, {"id": "example", "met": true, "quote": 0}],
                   "quotes": ["The learner understood everything."], "follow_up": "Next."}),
            "rule",
        ),
        SkillId::Visual => (
            json!({"scene": "vertex_form", "variable": "h", "effect": "The vertex moves sideways.", "prediction": "Where will the lowest point go?", "alternative": "table"}),
            json!({"scene": "shell", "variable": "h", "effect": "e", "prediction": "p", "alternative": "table"}),
            "rule",
        ),
        SkillId::Plot => (
            json!({"kind": "vertex_form", "params": [2, 2, 0], "axis_units": {"x": "1", "y": "1"}, "checkpoints": [[0, 4], [2, 0], [3, 1]]}),
            json!({"kind": "vertex_form", "params": [2, 2, 0], "axis_units": {"x": "1", "y": "1"}, "checkpoints": [[0, 4], [3, 2]]}),
            "mismatch",
        ),
        SkillId::Solid => (
            examples["accepted"]["payload"].clone(),
            examples["rejected"]["payload"].clone(),
            "rule",
        ),
        SkillId::Motion => (
            json!({"duration_ms": 9000, "keyframes": [{"t_ms": 0, "label": "Start"}, {"t_ms": 2250, "label": "Top"}, {"t_ms": 9000, "label": "End"}], "pause_points": [2250]}),
            json!({"duration_ms": 9000, "keyframes": [{"t_ms": 0, "label": "Start"}, {"t_ms": 9000, "label": "End"}], "pause_points": [3000]}),
            "rule",
        ),
        SkillId::Simulation => (
            json!({"model": "ohm", "inputs": [8, 12], "units": {"x": "V", "y": "A"}, "assumptions": ["Ideal 4 ohm resistor."], "trials": [[8, 2], [12, 3]]}),
            json!({"model": "ohm", "inputs": [8, 12], "units": {"x": "V", "y": "A"}, "assumptions": ["Ideal 4 ohm resistor."], "trials": [[8, 2], [12, 4]]}),
            "mismatch",
        ),
        SkillId::Exercise => (
            json!({"template": "t-height", "bounds": [{"param": "h", "min": -3, "max": 3}], "skill": "height"}),
            json!({"template": "t-coords", "bounds": [], "skill": "coords"}),
            "rule",
        ),
        SkillId::Exam => (
            json!({"coverage": ["height", "periods"], "template_ids": ["t-height", "t-period", "t-transfer"], "transfer": "t-transfer"}),
            json!({"coverage": ["height", "periods"], "template_ids": ["t-height", "t-period", "t-transfer"], "transfer": "t-transfer", "answer_key": "-3"}),
            "shape",
        ),
        SkillId::Review => (
            json!({"skill_ids": ["height", "periods"], "template_ids": ["t-height", "t-period"], "deferred": ["coords"]}),
            json!({"skill_ids": ["periods"], "template_ids": ["t-period"], "deferred": ["height", "coords"]}),
            "rule",
        ),
        SkillId::Transfer => (
            json!({"goal": "Size a cylindrical tank.", "limits": ["Radius 1 to 2 m."], "inputs": ["Height 3 m."], "acceptance": ["Volume within 1 %."], "defense": "What changes at radius 2 m?"}),
            json!({"goal": "Read https://example.org first.", "limits": [], "inputs": [], "acceptance": ["x"], "defense": "d"}),
            "forbidden",
        ),
        SkillId::Sources => (
            json!({"fragments": [{"excerpt": "src-1", "quote": "V = πr²h", "page": 2}], "claims": [{"text": "The cylinder formula multiplies base area by height.", "fragment": 0}], "gaps": []}),
            json!({"fragments": [{"excerpt": "src-1", "quote": "V = πr²h/3", "page": 2}], "claims": [], "gaps": []}),
            "rule",
        ),
        SkillId::Audit => (
            json!({"issues": [{"code": "table_mismatch", "fix": "Divide by 3 for a cone."}], "severity": "critical", "retest": "Recompute the table."}),
            // A model self-review cannot clear the core's critical finding.
            json!({"issues": [], "severity": "none", "retest": "Looks fine."}),
            "rule",
        ),
        SkillId::Language => (
            json!({"locale": "de", "explanation": "Ein Tank mit Radius 1 m und Höhe 3 m fasst 3π m³.", "terms": [{"term": "radius", "translation": "Radius"}, {"term": "height", "translation": "Höhe"}, {"term": "volume", "translation": "Volumen"}], "check": "Was passiert, wenn der Radius doppelt so groß wird?"}),
            json!({"locale": "de", "explanation": "Ein Tank mit Radius 5 m fasst 75π m³.", "terms": [{"term": "radius", "translation": "Radius"}, {"term": "height", "translation": "Höhe"}, {"term": "volume", "translation": "Volumen"}], "check": "Wie viel?"}),
            "rule",
        ),
    }
}

fn kind(e: &ContractError) -> &'static str {
    match e {
        ContractError::Mismatch { .. } => "mismatch",
        ContractError::Rule { .. } => "rule",
        ContractError::Forbidden { .. } => "forbidden",
        ContractError::RevealsAnswer { .. } => "reveals_answer",
        ContractError::Shape(_) => "shape",
        _ => "other",
    }
}

#[test]
fn valid_output_is_accepted_for_every_skill() {
    let c = ctx();
    for skill in SkillId::ALL {
        let (valid, _, _) = cases(*skill);
        let out = validate(*skill, &wrap(*skill, valid), &c)
            .unwrap_or_else(|e| panic!("{skill}: valid output refused: {e}"));
        assert_eq!(out.output, output_of(*skill));
        assert_eq!(out.references, ["task-1"]);
    }
}

#[test]
fn invalid_output_is_refused_for_every_skill() {
    let c = ctx();
    for skill in SkillId::ALL {
        let (_, invalid, want) = cases(*skill);
        let err = validate(*skill, &wrap(*skill, invalid), &c)
            .expect_err(&format!("{skill}: invalid output accepted"));
        assert_eq!(kind(&err), want, "{skill}: {err}");
    }
}

#[test]
fn envelope_rules_for_every_skill() {
    let c = ctx();
    for skill in SkillId::ALL {
        let (valid, _, _) = cases(*skill);
        // Wrong type.
        let other = if output_of(*skill) == OutputType::Hint {
            "lesson"
        } else {
            "hint"
        };
        let t = json!({"type": other, "payload": valid, "references": []}).to_string();
        assert!(
            matches!(
                validate(*skill, &t, &c),
                Err(ContractError::WrongType { .. })
            ),
            "{skill}"
        );
        // Unknown top-level key.
        let t = json!({"type": output_of(*skill).as_str(), "payload": valid, "references": [], "tool": "shell"}).to_string();
        assert!(
            matches!(
                validate(*skill, &t, &c),
                Err(ContractError::UnknownKey { .. })
            ),
            "{skill}"
        );
        // Invented reference.
        let t = json!({"type": output_of(*skill).as_str(), "payload": valid, "references": ["made-up"]}).to_string();
        assert!(
            matches!(
                validate(*skill, &t, &c),
                Err(ContractError::UnknownReference { .. })
            ),
            "{skill}"
        );
        // Prose around the JSON, truncated JSON, a non-object.
        for bad in [
            format!("Here you go: {}", wrap(*skill, valid.clone())),
            "{\"type\":".into(),
            "[1,2]".into(),
        ] {
            assert!(
                matches!(validate(*skill, &bad, &c), Err(ContractError::NotJson)),
                "{skill}"
            );
        }
        // A fenced reply is accepted.
        assert!(
            validate(
                *skill,
                &format!("```json\n{}\n```", wrap(*skill, valid)),
                &c
            )
            .is_ok(),
            "{skill}"
        );
    }
}

#[test]
fn limits_before_parsing() {
    let c = ctx();
    let deep = format!("{}{}", "[".repeat(13), "]".repeat(13));
    let t = format!(
        "{{\"type\":\"hint\",\"payload\":{{\"level\":\"principle\",\"text\":\"x\",\"d\":{deep}}},\"references\":[]}}"
    );
    assert!(matches!(
        validate(SkillId::Hint, &t, &c),
        Err(ContractError::Limit(_))
    ));
    let big = format!(
        "{{\"type\":\"hint\",\"payload\":{{\"level\":\"principle\",\"text\":\"{}\"}},\"references\":[]}}",
        "x".repeat(70_000)
    );
    assert!(matches!(
        validate(SkillId::Hint, &big, &c),
        Err(ContractError::Limit(_))
    ));
    let long_array = json!({"type": "review_set", "payload": {"skill_ids": vec!["height"; 51], "template_ids": [], "deferred": []}, "references": []});
    assert!(matches!(
        validate(SkillId::Review, &long_array.to_string(), &c),
        Err(ContractError::ArrayTooLong { .. })
    ));
}

#[test]
fn unavailable_handler_is_explicit_for_every_skill() {
    let full = ctx();
    let empty = SkillContext::default();
    let slots = ModelSlots::default();
    for skill in SkillId::ALL {
        // No model bound: refused with the slot, never routed elsewhere.
        assert!(
            matches!(
                slots.destination_for(*skill, false),
                Err(SlotError::Unbound { .. })
            ),
            "{skill}"
        );
        // Local tutor with the full context: a validated output, or an honest "unavailable".
        match (
            local_support(*skill),
            local::run(*skill, Activity::Task(Mode::Guided), &full),
        ) {
            (LocalSupport::Available, Ok(out)) => assert_eq!(out.output, output_of(*skill)),
            (LocalSupport::Unavailable(_), Err(LocalError::Unavailable { .. })) => {}
            (s, r) => panic!("{skill}: support {s:?} gave {r:?}"),
        }
        // With an empty context the local tutor never invents data and never panics.
        match local::run(*skill, Activity::Browsing, &empty) {
            Ok(out) => assert_ne!(
                out.verification,
                Verification::Verified,
                "{skill}: verified from nothing"
            ),
            Err(LocalError::Unavailable { .. }) => {}
            Err(e) => panic!("{skill}: {e}"),
        }
    }
}

#[test]
fn local_tutor_outputs_are_recomputed() {
    let c = ctx();
    let plot = local::run(SkillId::Plot, Activity::Browsing, &c).unwrap();
    assert_eq!(plot.verification, Verification::Verified);
    let solid = local::run(SkillId::Solid, Activity::Browsing, &c).unwrap();
    assert_eq!(solid.recomputed.unwrap()["volume_in_pi_cm3"], 4.0);
    let review = local::run(SkillId::Review, Activity::Browsing, &c).unwrap();
    assert_eq!(review.payload["skill_ids"], json!(["height", "periods"]));
    let mis = local::run(SkillId::Misconception, Activity::Browsing, &c).unwrap();
    assert_eq!(mis.payload["first_mismatch"], 3);
    let audit = local::run(SkillId::Audit, Activity::Browsing, &c).unwrap();
    assert_eq!(audit.recomputed.unwrap()["blocked"], true);
    let curriculum = local::run(SkillId::Curriculum, Activity::Browsing, &c).unwrap();
    assert_eq!(curriculum.payload["reserve_minutes"], 72);
    let hint = local::run(SkillId::Hint, Activity::Task(Mode::Guided), &c).unwrap();
    assert_eq!(hint.payload["level"], "principle");
}

#[test]
fn exam_blocks_every_skill_locally_and_for_models() {
    let c = ctx();
    let r = Registry::builtin();
    let dest = Destination {
        provider: ProviderKind::Anthropic,
        endpoint: "https://api.anthropic.com".into(),
        model: "claude-haiku-5-5".into(),
        args: Vec::new(),
        effort: None,
    };
    for skill in SkillId::ALL {
        for (activity, want) in [
            (
                Activity::Task(Mode::Exam),
                Blocked::ModeForbidsTutor { mode: Mode::Exam },
            ),
            (
                Activity::Task(Mode::Solo),
                Blocked::ModeForbidsTutor { mode: Mode::Solo },
            ),
            (
                Activity::Task(Mode::Review),
                Blocked::ModeForbidsTutor { mode: Mode::Review },
            ),
            (Activity::Assessment, Blocked::AssessmentRunning),
        ] {
            assert_eq!(
                local::run(*skill, activity, &c),
                Err(LocalError::Blocked(want)),
                "{skill}"
            );
            assert_eq!(
                prepare(
                    &r,
                    "req-x",
                    *skill,
                    activity,
                    &c,
                    dest.clone(),
                    Limits::ORDINARY,
                    None
                ),
                Err(PrepareError::Blocked(want)),
                "{skill}"
            );
        }
        assert!(
            prepare(
                &r,
                "req-x",
                *skill,
                Activity::Task(Mode::Guided),
                &c,
                dest.clone(),
                Limits::ORDINARY,
                None
            )
            .is_ok()
        );
    }
}

#[test]
fn payload_keys_of_routes_are_required() {
    // Removing any minimum key of routes.json from a valid payload is refused.
    let r = Registry::builtin();
    let c = ctx();
    for skill in SkillId::ALL {
        let (valid, _, _) = cases(*skill);
        for key in r.payload_keys(output_of(*skill)) {
            let mut p = valid.clone();
            p.as_object_mut().unwrap().remove(key);
            assert!(
                validate(*skill, &wrap(*skill, p), &c).is_err(),
                "{skill} without {key} accepted"
            );
        }
    }
}

#[test]
fn hidden_context_never_reaches_the_payload() {
    let r = Registry::builtin();
    let c = ctx();
    let dest = Destination {
        provider: ProviderKind::Anthropic,
        endpoint: "https://api.anthropic.com".into(),
        model: "claude-haiku-5-5".into(),
        args: Vec::new(),
        effort: None,
    };
    for skill in SkillId::ALL {
        let p = prepare(
            &r,
            "req-y",
            *skill,
            Activity::Browsing,
            &c,
            dest.clone(),
            Limits::ORDINARY,
            None,
        )
        .unwrap();
        let text = format!("{}{}", p.payload().system, p.payload().user);
        assert!(
            !text.contains("(2, 0)")
                && !text.contains("table_mismatch")
                && !text.contains("step_verified"),
            "{skill}"
        );
    }
}
