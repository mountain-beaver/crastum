//! Binding tests: every call goes through the JSON entry points the web bridge uses
//! (`js_*`), so the request and reply shapes are what JavaScript sees.

use super::*;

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

fn err(f: fn(&str) -> String, request: Value) -> Value {
    call(f, request.clone()).expect_err("expected an error")
}

fn packs() -> Vec<Pack> {
    builtin_packs().expect("built-in packs parse").to_vec()
}

fn wire(a: &Answer) -> Value {
    serde_json::to_value(a).expect("answer")
}

fn begin(pack: &Pack, task: &str, mode: &str, session: &str) -> Value {
    ok(
        js_session_begin,
        json!({"session_id": session, "pack_id": pack.id().as_str(), "pack_rev": pack.rev().0, "task_id": task, "mode": mode}),
    )
}

fn submit(snapshot: &Value, event: &str, answer: Value) -> Result<Value, Value> {
    call(
        js_attempt_submit,
        json!({"snapshot": snapshot, "client_event": event, "answer": answer, "now": 1000}),
    )
}

#[test]
fn delegates_to_core() {
    assert_eq!(super::sine_height(90.0).ok(), Some(1.0));
    assert_eq!(super::sine_height(270.0).ok(), Some(-1.0));
}

#[test]
fn catalog_lists_the_topics_and_then_the_lessons_without_keys() {
    let out: Value = serde_json::from_str(&pack_catalog()).unwrap();
    let list = out["ok"].as_array().expect("list");
    let ids: Vec<&str> = list.iter().map(|p| p["id"].as_str().unwrap()).collect();
    assert_eq!(ids.len(), super::BUILTIN_PACKS.len());
    assert_eq!(
        ids[..7],
        [
            "atlas.sine",
            "atlas.parabola",
            "atlas.slope",
            "atlas.harmonic",
            "atlas.ohm",
            "atlas.binary-search",
            "atlas.powers-of-two"
        ]
    );
    let text = out.to_string();
    for word in [
        "\"goal\"",
        "\"correct\"",
        "\"misconceptions\"",
        "\"hint\"",
        "\"answers\"",
    ] {
        assert!(!text.contains(word), "{word} leaked into the catalog");
    }
    for p in list {
        assert_eq!(p["digest"].as_str().unwrap().len(), 64);
        assert!(p["tasks"].as_array().unwrap().len() >= 4);
        assert!(p["tasks"][0]["input"]["kind"].is_string());
    }
}

/// Right and wrong in every task of every built-in pack, graded by the core through the
/// bindings: a catalogued wrong answer returns its repair, the solution solves the task.
#[test]
fn every_task_of_every_pack_grades_right_and_wrong_with_repair() {
    let mut tasks = 0;
    let packs = packs();
    let written: usize = super::BUILTIN_PACKS
        .iter()
        .map(|text| {
            let pack: Value = serde_json::from_str(text).unwrap();
            pack["tasks"].as_array().unwrap().len()
        })
        .sum();
    for pack in packs {
        for task in pack.tasks() {
            tasks += 1;
            let sid = format!("s-{}", task.id.as_str());
            let opened = begin(&pack, task.id.as_str(), "guided", &sid);
            assert_eq!(opened["view"]["task"], task.id.as_str());
            let text = opened.to_string();
            assert!(!text.contains("\"goal\""), "view leaks the key: {text}");
            let mut snapshot = opened["snapshot"].clone();
            assert!(snapshot.is_string(), "snapshots stay opaque text");
            let m = &task.misconceptions[0];
            let wrong = submit(&snapshot, "e-wrong", wire(&m.answers[0])).expect("wrong answer");
            assert_eq!(wrong["receipt"]["correct"], false, "{}", task.id.as_str());
            assert_eq!(
                wrong["receipt"]["misconception"]["repair"],
                m.repair.as_str()
            );
            assert_eq!(wrong["replayed"], false);
            snapshot = wrong["snapshot"].clone();
            let right = submit(&snapshot, "e-right", wire(&task.answer.solution())).expect("right");
            assert_eq!(right["receipt"]["correct"], true, "{}", task.id.as_str());
            assert_eq!(right["receipt"]["solved"], true);
            assert_eq!(right["view"]["attempts"], 2);
            let last = pack.tasks().last().unwrap().id == task.id;
            assert_eq!(
                right["next"].is_null(),
                last,
                "next task after {}",
                task.id.as_str()
            );
        }
    }
    assert!(written > 40);
    assert_eq!(tasks, written, "every built-in task was answered");
}

#[test]
fn a_repeated_submission_replays_and_another_answer_conflicts() {
    let pack = &packs()[0];
    let opened = begin(pack, "sine-30", "guided", "s-replay");
    let first = submit(
        &opened["snapshot"],
        "e-1",
        json!({"kind": "numeric", "value": 0.9}),
    )
    .unwrap();
    assert_eq!(first["replayed"], false);
    assert_eq!(first["view"]["attempts"], 1);
    // The same event again (a retry after a lost reply, a double click): same receipt,
    // nothing new recorded.
    let again = submit(
        &first["snapshot"],
        "e-1",
        json!({"kind": "numeric", "value": 0.9}),
    )
    .unwrap();
    assert_eq!(again["replayed"], true);
    assert_eq!(again["receipt"], first["receipt"]);
    assert_eq!(again["view"]["attempts"], 1);
    assert_eq!(again["snapshot"], first["snapshot"]);
    assert_eq!(again["attempt_id"], first["attempt_id"]);
    // The attempt id follows the native store's rule (session and event).
    let expected = attempt_id_for(
        &SessionId::new("s-replay").unwrap(),
        &ClientEventId::new("e-1").unwrap(),
    );
    assert_eq!(first["attempt_id"], expected.as_str());
    let conflict = submit(
        &first["snapshot"],
        "e-1",
        json!({"kind": "numeric", "value": 0.4}),
    )
    .unwrap_err();
    assert_eq!(conflict["code"], "conflict");
    assert_eq!(conflict["detail"]["cause"]["reason"], "conflict");
}

#[test]
fn receipts_are_re_derived_from_the_stored_session() {
    let pack = &packs()[0];
    let opened = begin(pack, "sine-30", "guided", "s-derive");
    let wrong = submit(
        &opened["snapshot"],
        "e-1",
        json!({"kind": "numeric", "value": 0.9}),
    )
    .unwrap();
    let right = submit(
        &wrong["snapshot"],
        "e-2",
        json!({"kind": "numeric", "value": 0.5}),
    )
    .unwrap();
    let derived = ok(js_session_receipts, json!({"snapshot": right["snapshot"]}));
    let list = derived.as_array().expect("a list");
    assert_eq!(list.len(), 2);
    assert_eq!(list[0]["receipt"], wrong["receipt"]);
    assert_eq!(list[1]["receipt"], right["receipt"]);
    assert_eq!(list[1]["submitted_utc"], 1000);
    // A session without attempts has none; a damaged snapshot is refused.
    assert_eq!(
        ok(js_session_receipts, json!({"snapshot": opened["snapshot"]})),
        json!([])
    );
    assert_eq!(
        err(js_session_receipts, json!({"snapshot": "{}"}))["code"],
        "corrupt"
    );
}

#[test]
fn an_unreadable_expression_reports_where_it_failed() {
    let pack = &packs()[1];
    let opened = begin(pack, "write-shifted", "guided", "s-expr");
    let e = submit(
        &opened["snapshot"],
        "e-x",
        json!({"kind": "expression", "text": "(x - 2)^2 -"}),
    )
    .unwrap_err();
    assert_eq!(e["code"], "session");
    assert_eq!(
        e["answer"],
        json!({"kind": "expression", "code": "expr_syntax", "at": 11, "expected": e["answer"]["expected"]})
    );
    assert!(e["answer"]["expected"].is_string());
    assert_eq!(e["retryable"], false);
}

#[test]
fn exam_and_solo_sessions_offer_no_hints_and_exam_withholds_repair() {
    let pack = &packs()[0];
    let solo = begin(pack, "sine-30", "solo", "s-solo");
    assert_eq!(solo["view"]["policy"]["hints"], false);
    let h = call(
        js_hint_request,
        json!({"snapshot": solo["snapshot"], "client_event": "h-1", "now": 1}),
    )
    .unwrap_err();
    assert_eq!(h["code"], "session");
    assert_eq!(h["detail"]["cause"]["reason"], "hints_unavailable");
    let exam = begin(pack, "sine-30", "exam", "s-exam");
    let r = submit(
        &exam["snapshot"],
        "e-1",
        json!({"kind": "numeric", "value": 0.866}),
    )
    .unwrap();
    assert!(r["receipt"]["correct"].is_null());
    assert!(
        r["receipt"]["misconception"].is_null(),
        "exam shows no repair"
    );
    // Review 02: nothing else in the reply carries the verdict either.
    assert!(r.get("attempt").is_none(), "no graded attempt in the reply");
    assert!(r["attempt_id"].as_str().unwrap().starts_with("a-"));
    let guided = begin(pack, "sine-30", "guided", "s-guided");
    let hint = ok(
        js_hint_request,
        json!({"snapshot": guided["snapshot"], "client_event": "h-1", "now": 1}),
    );
    assert_eq!(hint["hint"]["kind"], "text");
    assert_eq!(hint["view"]["hints_used"], 1);
}

/// WP-03a: the web bindings give the same ladder as the native store: the core decides
/// the level, a repeated event returns the record, the solution needs the offer and the
/// confirmation.
#[test]
fn the_help_ladder_is_the_cores_through_the_bindings() {
    let pack = &packs()[0];
    let s = begin(pack, "sine-210", "guided", "s-ladder");
    assert_eq!(s["view"]["next_hint"], "principle");
    let hint = |snapshot: &Value, event: &str| {
        call(
            js_hint_request,
            json!({"snapshot": snapshot, "client_event": event, "now": 5}),
        )
    };
    let first = hint(&s["snapshot"], "h-1").unwrap();
    assert_eq!(
        (&first["level"], &first["replayed"]),
        (&json!("principle"), &json!(false))
    );
    let again = hint(&first["snapshot"], "h-1").unwrap();
    assert_eq!(again["replayed"], true);
    assert_eq!(again["hint"], first["hint"]);
    assert_eq!(
        again["snapshot"], first["snapshot"],
        "nothing new is recorded"
    );
    assert_eq!(again["view"]["help"][0]["content"], first["hint"]);
    // The solution is next: no hint request gives it, no confirmation without an offer.
    let refused = hint(&first["snapshot"], "h-2").unwrap_err();
    assert_eq!(
        refused["detail"]["cause"]["reason"],
        "solution_needs_confirmation"
    );
    let confirm = |snapshot: &Value, event: &str| {
        call(
            js_solution_confirm,
            json!({"snapshot": snapshot, "client_event": event, "now": 6}),
        )
    };
    assert_eq!(
        confirm(&first["snapshot"], "c-1").unwrap_err()["detail"]["cause"]["reason"],
        "solution_not_offered"
    );
    let offered = ok(js_solution_offer, json!({"snapshot": first["snapshot"]}));
    assert_eq!(offered["view"]["solution_offered"], true);
    let declined = ok(
        js_solution_decline,
        json!({"snapshot": offered["snapshot"]}),
    );
    assert_eq!(declined["snapshot"], first["snapshot"]);
    let shown = confirm(&offered["snapshot"], "c-1").unwrap();
    assert_eq!(
        (&shown["level"], &shown["replayed"]),
        (&json!("worked_example"), &json!(false))
    );
    assert_eq!(shown["hint"]["kind"], "answer");
    assert_eq!(shown["view"]["solution_offered"], false);
    // WP-03b: the shown solution finishes the task, in the web bindings as in the core.
    assert_eq!(first["view"]["phase"], "before_commit");
    assert!(first["view"]["outcome"].is_null());
    assert_eq!(shown["view"]["phase"], "done");
    assert_eq!(shown["view"]["outcome"], "solution_viewed");
    assert_eq!(shown["view"]["can_submit"], false);
    let late = submit(
        &shown["snapshot"],
        "e-1",
        json!({"kind": "numeric", "value": -0.5}),
    );
    assert_eq!(
        late.unwrap_err()["detail"]["cause"]["reason"],
        "episode_done"
    );
    let once_more = confirm(&shown["snapshot"], "c-2").unwrap();
    assert_eq!(once_more["replayed"], true);
    assert_eq!(once_more["snapshot"], shown["snapshot"]);
}

#[test]
fn drafts_are_sequenced_and_reopen_with_the_session() {
    let pack = &packs()[0];
    let opened = begin(pack, "highest-point", "guided", "s-draft");
    let d = ok(
        js_draft_save,
        json!({"snapshot": opened["snapshot"], "seq": 3, "scene": {"kind": "unit_circle", "values": [58]}}),
    );
    assert_eq!(d["view"]["scene"]["values"], json!([58]));
    let stale = call(js_draft_save, json!({"snapshot": d["snapshot"], "seq": 2, "scene": {"kind": "unit_circle", "values": [60]}})).unwrap_err();
    assert_eq!(stale["code"], "conflict");
    let reopened = ok(js_session_open, json!({"snapshot": d["snapshot"]}));
    assert_eq!(reopened["view"]["draft_seq"], 3);
}

#[test]
fn runs_resume_and_finish_once_with_the_result() {
    let pack = &packs()[0];
    let run = ok(
        js_run_start,
        json!({"run_id": "r-1", "kind": "exam", "pack_id": "atlas.sine", "pack_rev": 1, "now": 5}),
    );
    assert_eq!(run["total"], pack.tasks().len());
    assert!(run["snapshot"].is_string());
    assert!(!run["current"].to_string().contains("\"expected\""));
    // The same request is the same run (seed from the id).
    let again = ok(
        js_run_start,
        json!({"run_id": "r-1", "kind": "exam", "pack_id": "atlas.sine", "pack_rev": 1, "now": 5}),
    );
    assert_eq!(again["snapshot"], run["snapshot"]);
    let paused = ok(
        js_run_pending_save,
        json!({"snapshot": run["snapshot"], "text": "0.5"}),
    );
    let resumed = ok(js_run_status, json!({"snapshot": paused["snapshot"]}));
    assert_eq!(resumed["current"]["pending"], "0.5");
    let early = call(
        js_run_finish,
        json!({"snapshot": resumed["snapshot"], "now": 6}),
    )
    .unwrap_err();
    assert_eq!(early["code"], "assessment");
    let mut snap = resumed["snapshot"].clone();
    for _ in 0..pack.tasks().len() {
        let cur = ok(js_run_status, json!({"snapshot": snap}));
        let id = cur["current"]["prompt"].as_str().unwrap();
        let task = pack.tasks().iter().find(|t| t.prompt == id).unwrap();
        snap = ok(
            js_run_answer,
            json!({"snapshot": snap, "answer": wire(&task.answer.solution())}),
        )["snapshot"]
            .clone();
    }
    let done = ok(js_run_finish, json!({"snapshot": snap, "now": 7}));
    assert_eq!(done["result"]["score"], pack.tasks().len());
    let twice = ok(
        js_run_finish,
        json!({"snapshot": done["snapshot"], "now": 99}),
    );
    assert_eq!(
        twice["result"], done["result"],
        "finishing again returns the first result"
    );
    let transfer = ok(
        js_run_start,
        json!({"run_id": "r-2", "kind": "delayed_transfer", "pack_id": "atlas.sine", "pack_rev": 1, "now": 5}),
    );
    assert!(transfer["total"].as_u64().unwrap() < pack.tasks().len() as u64);
}

#[test]
fn plan_propose_apply_undo_and_a_stale_base_conflicts() {
    let empty = json!({"revisions": [], "active": null});
    let node = |id: &str| json!({"id": id, "title": id, "requires": [], "minutes": 60});
    let c = json!({"days_per_week": 4, "minutes_per_session": 30, "weeks": 4});
    let p1 = ok(
        js_plan_propose,
        json!({"book": empty, "goal": "Math for robotics", "constraints": c, "nodes": [node("slope"), node("parabola")]}),
    );
    let a1 = ok(js_plan_apply, json!({"book": empty, "proposal": p1}));
    assert_eq!(a1["rev"], 1);
    let p2 = ok(
        js_plan_propose_placement,
        json!({"book": a1["book"], "passed": ["slope"]}),
    );
    let a2 = ok(js_plan_apply, json!({"book": a1["book"], "proposal": p2}));
    assert_eq!(a2["rev"], 2);
    assert_eq!(
        a2["book"]["revisions"][1]["content"]["placed"],
        json!(["slope"])
    );
    let u = ok(js_plan_undo, json!({"book": a2["book"]}));
    assert_eq!(u["rev"], 1);
    let stale = call(js_plan_apply, json!({"book": a2["book"], "proposal": p2})).unwrap_err();
    assert_eq!(stale["code"], "conflict");
    let none = call(js_plan_undo, json!({"book": empty})).unwrap_err();
    assert_eq!(none["code"], "plan");
    let long = "x".repeat(201);
    let bad = call(
        js_plan_propose,
        json!({"book": empty, "goal": long, "constraints": c, "nodes": [node("a")]}),
    )
    .unwrap_err();
    assert_eq!(bad["code"], "invalid");
}

#[test]
fn bad_input_is_refused_with_typed_errors_and_never_panics() {
    assert_eq!(
        err(js_session_open, json!({"snapshot": "{\"not\": 1}"}))["code"],
        "corrupt"
    );
    assert_eq!(
        err(js_session_open, json!({"snapshot": 5}))["code"],
        "invalid"
    );
    assert_eq!(
        err(
            js_session_begin,
            json!({"session_id": "s", "pack_id": "atlas.nope", "pack_rev": 1, "task_id": "t", "mode": "guided"})
        )["code"],
        "not_found"
    );
    assert_eq!(
        err(
            js_session_begin,
            json!({"session_id": "bad id!", "pack_id": "atlas.sine", "pack_rev": 1, "task_id": "t", "mode": "guided"})
        )["code"],
        "invalid"
    );
    assert_eq!(
        err(js_run_status, json!({"snapshot": "[]"}))["code"],
        "corrupt"
    );
    assert_eq!(
        err(js_plan_check, json!({"book": {"revisions": 3}}))["code"],
        "corrupt"
    );
    assert_eq!(
        err(js_session_begin, json!({"extra": 1}))["code"],
        "invalid"
    );
    let out: Value = serde_json::from_str(&js_session_open("not json")).unwrap();
    assert_eq!(out["err"]["code"], "invalid");
    let big = "x".repeat(MAX_REQUEST_BYTES + 1);
    let out: Value = serde_json::from_str(&js_session_open(&big)).unwrap();
    assert_eq!(out["err"]["detail"]["reason"], "is too large");
    // A snapshot from another pack revision or a forged task is refused as corrupt.
    let opened = begin(&packs()[0], "sine-30", "guided", "s-forge");
    let forged = opened["snapshot"].as_str().unwrap().replace("0.5", "0.25");
    assert_eq!(
        err(js_session_open, json!({"snapshot": forged}))["code"],
        "corrupt"
    );
}

#[test]
fn seeds_follow_the_native_rule() {
    assert_eq!(seed_for(Some(7), "x"), 7);
    let derived = seed_for(None, "s-1");
    let hex = sha256_hex(b"atlas-seed\ns-1");
    assert_eq!(derived, u64::from_str_radix(&hex[..16], 16).unwrap());
}
