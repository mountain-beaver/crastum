//! Stage 04 binding tests through the JSON entry points (`js_*`), with the history kept
//! the way the web store keeps it.

use crate::*;
use serde_json::{Value, json};

fn call(f: fn(&str) -> String, request: Value) -> Result<Value, Value> {
    let out: Value = serde_json::from_str(&f(&request.to_string())).expect("reply is JSON");
    match (out.get("ok"), out.get("err")) {
        (Some(ok), None) => Ok(ok.clone()),
        (None, Some(err)) => Err(err.clone()),
        _ => panic!("reply is neither ok nor err: {out}"),
    }
}

fn ok(f: fn(&str) -> String, request: Value) -> Value {
    call(f, request.clone()).unwrap_or_else(|e| panic!("{request} failed: {e}"))
}

fn code(f: fn(&str) -> String, request: Value) -> String {
    call(f, request).expect_err("expected an error")["code"]
        .as_str()
        .unwrap()
        .to_owned()
}

const T0: i64 = 1_797_411_600_000;
const DAY: i64 = 86_400_000;

fn begin(task: &str, id: &str) -> Value {
    ok(
        js_session_begin,
        json!({"session_id": id, "pack_id": "atlas.sine", "pack_rev": 1, "task_id": task, "mode": "guided"}),
    )
}

#[test]
fn evidence_is_checked_and_travels_with_the_attempt() {
    assert_eq!(
        ok(
            js_evidence_check,
            json!({"evidence": {"reasoning": "a\r\nb", "confidence": 3}})
        ),
        json!({"reasoning": "a\nb", "confidence": 3})
    );
    assert_eq!(
        ok(js_evidence_check, json!({"evidence": {"reasoning": "  "}})),
        Value::Null
    );
    for bad in [
        json!({"confidence": 0}),
        json!({"reasoning": "\u{1b}"}),
        json!({"mood": 1}),
    ] {
        assert_eq!(code(js_evidence_check, json!({"evidence": bad})), "invalid");
    }
    let s = begin("sine-30", "s-1");
    let ev = json!({"reasoning": "the horizontal side", "confidence": 5});
    let first = ok(
        js_attempt_submit,
        json!({"snapshot": s["snapshot"], "client_event": "e-1", "answer": {"kind": "numeric", "value": 0.866}, "now": T0, "evidence": ev}),
    );
    let rec = &first["evidence"];
    assert_eq!(rec["attempt_id"], first["attempt_id"]);
    assert_eq!(rec["topic"], "atlas.sine");
    assert_eq!(rec["confidence"], 5);
    // The grade does not depend on the evidence.
    let plain = ok(
        js_attempt_submit,
        json!({"snapshot": s["snapshot"], "client_event": "e-1", "answer": {"kind": "numeric", "value": 0.866}, "now": T0}),
    );
    assert_eq!(plain["receipt"], first["receipt"]);
    assert!(plain.get("evidence").is_none());
    // A retry must carry the stored evidence.
    let retry = json!({"snapshot": first["snapshot"], "client_event": "e-1", "answer": {"kind": "numeric", "value": 0.866}, "now": T0 + 1, "evidence": ev, "recorded_evidence": ev});
    assert_eq!(ok(js_attempt_submit, retry)["replayed"], true);
    let other = json!({"snapshot": first["snapshot"], "client_event": "e-1", "answer": {"kind": "numeric", "value": 0.866}, "now": T0 + 1, "recorded_evidence": ev});
    assert_eq!(code(js_attempt_submit, other), "conflict");
    // The session's review memory moves when the task ends.
    let r = ok(js_session_review, json!({"snapshot": first["snapshot"]}));
    assert_eq!(r["skill"], "atlas.sine/sine-30");
    assert_eq!(r["state"], Value::Null, "guided mode allows a retry");
}

#[test]
fn review_answers_queue_and_repairs_follow_the_native_rules() {
    // A first-try lesson success seeds the memory.
    let s = begin("sine-30", "s-1");
    let a = ok(
        js_attempt_submit,
        json!({"snapshot": s["snapshot"], "client_event": "e-1", "answer": {"kind": "numeric", "value": 0.5}, "now": T0}),
    );
    let state = ok(js_session_review, json!({"snapshot": a["snapshot"]}))["state"].clone();
    assert_eq!(state["scheduler"]["name"], "fsrs");
    let reviews = json!([{"skill": "atlas.sine/sine-30", "memory": state}]);
    let q = ok(
        js_review_queue,
        json!({"reviews": reviews, "now": T0 + 60_000}),
    );
    assert_eq!(q["items"], json!([]));
    let later = T0 + 10 * DAY;
    let q = ok(js_review_queue, json!({"reviews": reviews, "now": later}));
    assert_eq!(q["items"][0]["kind"], "delayed_transfer");
    assert_eq!(q["items"][0]["reason"], "transfer");
    assert_eq!(q["items"][0]["pack_rev"], 1);
    assert!(q["items"][0]["task_view"].get("answer").is_none());
    let req = json!({"pack_id": "atlas.sine", "pack_rev": 1, "task_id": "sine-30", "kind": "delayed_transfer",
        "client_event": "r-1", "answer": {"kind": "numeric", "value": 0.5}, "state": state, "now": later,
        "evidence": {"confidence": 4}});
    let out = ok(js_review_answer, req.clone());
    assert_eq!(out["receipt"]["grade"], "delayed_transfer");
    assert_eq!(out["replayed"], false);
    assert_eq!(out["evidence"]["topic"], "atlas.sine");
    let record = out["record"].clone();
    // A retry with what the store holds replays; another answer under the event conflicts.
    let mut retry = req.clone();
    retry["recorded"] = json!({"record": record, "evidence": {"confidence": 4}});
    let again = ok(js_review_answer, retry.clone());
    assert_eq!(
        (again["replayed"].clone(), again["receipt"].clone()),
        (json!(true), out["receipt"].clone())
    );
    retry["answer"] = json!({"kind": "numeric", "value": 0.4});
    assert_eq!(code(js_review_answer, retry), "conflict");
    // Today's answers count against the limit.
    let reviews = json!([{"skill": "atlas.sine/sine-30", "memory": out["state"]}]);
    let q = ok(
        js_review_queue,
        json!({"reviews": reviews, "review_answers": [record], "limit": 1, "now": later + 1}),
    );
    assert_eq!(
        (q["answered_today"].clone(), q["remaining_today"].clone()),
        (json!(1), json!(0))
    );
    // The same misconception in two sessions brings a repair forward.
    let s2 = begin("sign-210", "s-2");
    let w1 = ok(
        js_attempt_submit,
        json!({"snapshot": s2["snapshot"], "client_event": "e-2", "answer": {"kind": "choice", "key": "pos"}, "now": T0}),
    );
    let s3 = begin("sine-210", "s-3");
    let w2 = ok(
        js_attempt_submit,
        json!({"snapshot": s3["snapshot"], "client_event": "e-3", "answer": {"kind": "numeric", "value": 0.5}, "now": T0 + 1}),
    );
    let q = ok(
        js_review_queue,
        json!({"sessions": [w1["snapshot"], w2["snapshot"]], "now": T0 + 2}),
    );
    assert_eq!(q["items"][0]["reason"], "repair");
    assert_eq!(q["items"][0]["tag"], "quadrant-sign");
    assert_eq!(
        q["items"][0]["task"], "sine-210",
        "a produced-answer task is preferred"
    );
    // Refusals.
    let mut bad = req.clone();
    bad["task_id"] = json!("sign-210");
    bad["answer"] = json!({"kind": "choice", "key": "neg"});
    assert_eq!(code(js_review_answer, bad), "invalid");
    assert_eq!(
        code(js_review_queue, json!({"limit": 201, "now": later})),
        "invalid"
    );
    // A multi-select first try is picking: weak evidence, not an independent success.
    let ms = begin("same-sine", "s-4");
    let solved = ok(
        js_attempt_submit,
        json!({"snapshot": ms["snapshot"], "client_event": "e-4", "answer": {"kind": "multi_select", "keys": ["a150", "a390"]}, "now": T0}),
    );
    assert_eq!(solved["receipt"]["solved"], true);
    let st = ok(js_session_review, json!({"snapshot": solved["snapshot"]}));
    assert_eq!(st["state"]["last_grade"], "weak_first_try");
    assert!(
        st["state"]
            .get("first_success_utc")
            .is_none_or(Value::is_null)
    );
    // Built-in packs are never taken from request text.
    let sine = include_str!("../../../../packs/sine.json");
    assert_eq!(code(js_knowledge_map, json!({"pack": sine})), "invalid");
    assert_eq!(
        code(
            js_review_queue,
            json!({"day_start_utc": i64::MIN, "now": later})
        ),
        "invalid"
    );
    let next = ok(js_schedule_next, json!({"grade": "first_try", "now": T0}));
    assert_eq!(next["reps"], 1);
}

#[test]
fn map_calibration_plan_graph_and_mixed_checks() {
    let s = begin("sine-30", "s-1");
    let a = ok(
        js_attempt_submit,
        json!({"snapshot": s["snapshot"], "client_event": "e-1", "answer": {"kind": "numeric", "value": 0.5}, "now": T0, "evidence": {"confidence": 2}}),
    );
    let m = ok(
        js_knowledge_map,
        json!({"pack_id": "atlas.sine", "pack_rev": 1, "sessions": [a["snapshot"]]}),
    );
    let node = m["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["id"] == "sine-30")
        .unwrap()
        .clone();
    assert_eq!(node["category"], "first_try");
    // The generated fixture maps from its text.
    let generated = include_str!("../../../../packs/fixtures/generated/pythagoras.json");
    let g = ok(js_knowledge_map, json!({"pack": generated}));
    assert_eq!(g["nodes"].as_array().unwrap().len(), 2);
    let cal = ok(
        js_calibration,
        json!({"evidence": [a["evidence"]], "sessions": [a["snapshot"]]}),
    );
    assert_eq!(cal[0]["topic"], "atlas.sine");
    assert_eq!(cal[0]["unsure_but_right"], 1);
    // Plan graph from the plan book.
    let empty = json!({"revisions": [], "active": null});
    assert_eq!(code(js_plan_graph, json!({"book": empty})), "not_found");
    let node =
        |id: &str, req: &[&str]| json!({"id": id, "title": id, "requires": req, "minutes": 60});
    let p = ok(
        js_plan_propose,
        json!({"book": empty, "goal": "Trig", "constraints": {"days_per_week": 4, "minutes_per_session": 30, "weeks": 4}, "nodes": [node("a", &[]), node("b", &["a"]), node("c", &["b"])]}),
    );
    let book = ok(js_plan_apply, json!({"book": empty, "proposal": p}))["book"].clone();
    let gph = ok(js_plan_graph, json!({"book": book, "done": ["a"]}));
    let states: Vec<&str> = gph["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["state"].as_str().unwrap())
        .collect();
    assert_eq!(states, ["done", "current", "locked"]);
    // A mixed check over two packs, answered with evidence, finished, then calibrated.
    let packs =
        json!([{"pack_id": "atlas.sine", "pack_rev": 1}, {"pack_id": "atlas.ohm", "pack_rev": 1}]);
    let run = ok(
        js_mixed_check_start,
        json!({"run_id": "m-1", "kind": "quick_check", "packs": packs, "per_pack": 1, "now": T0}),
    );
    assert_eq!(run["total"], 2);
    let again = ok(
        js_mixed_check_start,
        json!({"run_id": "m-1", "kind": "quick_check", "packs": packs, "per_pack": 1, "now": T0}),
    );
    assert_eq!(
        again["snapshot"], run["snapshot"],
        "seeded by the run identifier"
    );
    assert_eq!(
        code(
            js_mixed_check_start,
            json!({"run_id": "m-2", "kind": "quick_check", "packs": [], "now": T0})
        ),
        "assessment"
    );
    let mut snap = run["snapshot"].clone();
    let mut evidence = Vec::new();
    let mut topics = Vec::new();
    for _ in 0..2 {
        let status = ok(js_run_status, json!({"snapshot": snap}));
        topics.push(status["current"]["source"]["pack"].clone());
        let ans = match status["current"]["input"]["kind"].as_str().unwrap() {
            "numeric" => json!({"kind": "numeric", "value": 1}),
            "boolean" => json!({"kind": "boolean", "value": true}),
            "choice" => {
                json!({"kind": "choice", "key": status["current"]["input"]["options"][0]["key"]})
            }
            "multi_select" => {
                json!({"kind": "multi_select", "keys": [status["current"]["input"]["options"][0]["key"]]})
            }
            "scene" => status["current"]["scene"]["start"].clone(),
            other => panic!("unexpected input {other}"),
        };
        let r = ok(
            js_run_answer,
            json!({"snapshot": snap, "answer": ans, "evidence": {"confidence": 3}, "now": T0 + 5}),
        );
        evidence.push(r["evidence"].clone());
        snap = r["snapshot"].clone();
    }
    assert_eq!(
        evidence
            .iter()
            .map(|e| e["topic"].clone())
            .collect::<Vec<_>>(),
        topics
    );
    let open = ok(
        js_calibration,
        json!({"evidence": evidence, "runs": [{"snapshot": snap}]}),
    );
    assert_eq!(open, json!([]), "an open run reveals nothing");
    let fin = ok(js_run_finish, json!({"snapshot": snap, "now": T0 + 6}));
    let cal = ok(
        js_calibration,
        json!({"evidence": evidence, "runs": [{"snapshot": fin["snapshot"]}]}),
    );
    assert_eq!(
        cal.as_array()
            .unwrap()
            .iter()
            .map(|c| c["answered"].as_u64().unwrap())
            .sum::<u64>(),
        2
    );
}

#[test]
fn the_solids_lab_runs_through_the_core() {
    let lab = ok(js_lab_pack, json!({}));
    assert_eq!(lab["id"], "atlas.solids");
    assert!(!lab.to_string().contains("\"correct\""));
    let catalog: Value = serde_json::from_str(&pack_catalog()).unwrap();
    assert_eq!(
        catalog["ok"].as_array().unwrap().len(),
        7,
        "the lab stays out of the catalog"
    );
    let s = ok(
        js_session_begin,
        json!({"session_id": "lab-1", "pack_id": "atlas.solids", "pack_rev": 1, "task_id": "predict-cone", "mode": "guided"}),
    );
    let wrong = ok(
        js_attempt_submit,
        json!({"snapshot": s["snapshot"], "client_event": "e-1", "answer": {"kind": "choice", "key": "half"}, "now": T0}),
    );
    assert_eq!(
        wrong["receipt"]["misconception"]["tag"],
        "cone-half-cylinder"
    );
    let r = ok(
        js_lab_reading,
        json!({"shape": "cone", "radius_cm": 3, "height_cm": 6, "slice_percent": 50}),
    );
    assert_eq!(r["measurements"]["volume_in_pi_cm3"], 18.0);
    assert_eq!(
        code(
            js_lab_reading,
            json!({"shape": "cone", "radius_cm": 9, "height_cm": 6, "slice_percent": 50})
        ),
        "invalid"
    );
}

#[test]
fn the_history_cap_is_above_what_the_web_store_can_hold() {
    // Review 04ui M1: with a cap of 5000 the store refused every write after 5000 answers.
    let s = begin("sine-30", "s-1");
    let a = ok(
        js_attempt_submit,
        json!({"snapshot": s["snapshot"], "client_event": "e-1", "answer": {"kind": "numeric", "value": 0.5}, "now": T0, "evidence": {"confidence": 2}}),
    );
    let state = ok(js_session_review, json!({"snapshot": a["snapshot"]}))["state"].clone();
    let later = T0 + 10 * DAY;
    let answer = ok(
        js_review_answer,
        json!({"pack_id": "atlas.sine", "pack_rev": 1, "task_id": "sine-30", "kind": "delayed_transfer",
            "client_event": "r-0", "answer": {"kind": "numeric", "value": 0.5}, "state": state, "now": later}),
    );
    let record = answer["record"].clone();
    let n = 5001;
    let records: Vec<Value> = (0..n)
        .map(|i| {
            let mut r = record.clone();
            r["client_event"] = json!(format!("r-{i}"));
            r
        })
        .collect();
    let reviews = json!([{"skill": "atlas.sine/sine-30", "memory": answer["state"]}]);
    let q = ok(
        js_review_queue,
        json!({"reviews": reviews, "review_answers": records, "now": later + 1}),
    );
    assert_eq!(q["answered_today"], json!(n));
    let evidence = vec![a["evidence"].clone(); n];
    ok(
        js_calibration,
        json!({"evidence": evidence, "sessions": [a["snapshot"]]}),
    );
    // The guard still holds one past its limit.
    let too_many = vec![a["evidence"].clone(); crate::learning::MAX_HISTORY_ITEMS + 1];
    assert_eq!(
        code(js_calibration, json!({"evidence": too_many})),
        "invalid"
    );
}

/// WP-01 (grading by the first submission), the same traces and the same expectations as
/// the native store's `crates/store/tests/grading.rs`: both call the core's
/// `session_review`, so the web store cannot grade differently.
#[test]
fn a_corrected_pick_moves_the_review_memory_as_in_the_native_store() {
    let submit = |snapshot: &Value, event: &str, answer: Value, now: i64| {
        ok(
            js_attempt_submit,
            json!({"snapshot": snapshot, "client_event": event, "answer": answer, "now": now}),
        )
    };
    let review = |snapshot: &Value, state: &Value| {
        ok(
            js_session_review,
            json!({"snapshot": snapshot, "state": state}),
        )
    };
    let pick = |k: &str| json!({"kind": "choice", "key": k});

    // A wrong pick, then the right one: no card at any point.
    let s = begin("sign-210", "s-cycle");
    let wrong = submit(&s["snapshot"], "c-1", pick("pos"), T0);
    assert_eq!(wrong["receipt"]["correct"], false);
    assert_eq!(
        review(&wrong["snapshot"], &Value::Null)["state"],
        Value::Null
    );
    let right = submit(&wrong["snapshot"], "c-2", pick("neg"), T0 + 1000);
    assert_eq!(right["receipt"]["correct"], true);
    let r = review(&right["snapshot"], &Value::Null);
    assert_eq!(r["skill"], "atlas.sine/sign-210");
    assert_eq!(r["state"], Value::Null);
    // A repeated delivery returns the original receipt and the same snapshot.
    let again = submit(&right["snapshot"], "c-2", pick("neg"), T0 + 2000);
    assert_eq!(again["replayed"], true);
    assert_eq!(again["receipt"], right["receipt"]);

    // The right first pick: a card, weak evidence, no clock.
    let f = begin("sign-210", "s-first");
    let first = submit(&f["snapshot"], "c-1", pick("neg"), T0);
    let card = review(&first["snapshot"], &Value::Null)["state"].clone();
    assert_eq!(card["last_grade"], "weak_first_try");
    assert!(card.get("first_success_utc").is_none_or(Value::is_null));
    // A later correction is a miss on that card.
    let missed = review(&right["snapshot"], &card)["state"].clone();
    assert_eq!(missed["last_grade"], "not_yet");
    assert_eq!(missed["lapses"], 1);
    assert!(missed.get("first_success_utc").is_none_or(Value::is_null));

    // A corrected number is still an independent success with a clock.
    let n = begin("sine-210", "s-num");
    let a = submit(
        &n["snapshot"],
        "c-1",
        json!({"kind": "numeric", "value": 0.5}),
        T0,
    );
    let b = submit(
        &a["snapshot"],
        "c-2",
        json!({"kind": "numeric", "value": -0.5}),
        T0 + 1000,
    );
    let card = review(&b["snapshot"], &Value::Null)["state"].clone();
    assert_eq!(card["last_grade"], "after_retries");
    assert_eq!(card["first_success_utc"], json!(T0 + 1000));
}
