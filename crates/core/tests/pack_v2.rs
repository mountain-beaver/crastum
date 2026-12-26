//! Pack schema 2 (stage 01b): every answer kind, scenes with tables, misconceptions,
//! sources, the prerequisite graph and limits, each failing rule with its stable code and
//! JSON Pointer; sessions and assessments on every contract; schema 1 still parses.

use atlas_core::answer::{Answer, Feedback, InputSpec};
use atlas_core::assessment::{AssessmentKind, AssessmentRun, items_from_pack};
use atlas_core::model::{AttemptId, ClientEventId, Mode, RunId, SessionId, TaskId, UtcMillis};
use atlas_core::pack::{IssueKind, Pack, PackError, all_codes};
use atlas_core::scene::{SceneKind, SceneState};
use atlas_core::session::{HintContent, HintLevel, Session, SessionError};
use serde_json::{Value, json};

const V1: &str = include_str!("../../../reference/contracts/parabola.json");

fn base() -> Value {
    json!({
        "schema": 2, "id": "test.pack", "rev": 1, "locale": "en", "title": "Test pack",
        "goals": ["b"],
        "tasks": [
            {"id": "a", "title": "A", "prompt": "Prompt A", "hint": "Hint A",
             "answer": {"kind": "numeric", "value": 3.25, "abs_tol": 0.001}},
            {"id": "b", "requires": ["a"], "title": "B", "prompt": "Prompt B", "hint": "Hint B",
             "answer": {"kind": "integer", "value": 7}}
        ]
    })
}

fn with_answer(answer: Value) -> Value {
    let mut v = base();
    v["tasks"][0]["answer"] = answer;
    v
}

fn with_scene(scene: Value) -> Value {
    let mut v = base();
    v["tasks"][0]["scene"] = scene;
    v
}

fn problems(v: &Value) -> Vec<(String, String)> {
    Pack::check(&v.to_string())
        .problems
        .into_iter()
        .map(|p| (p.code.to_owned(), p.path))
        .collect()
}

#[track_caller]
fn assert_issue(v: &Value, code: &str, path: &str) {
    let found = problems(v);
    assert!(
        found.iter().any(|(c, p)| c == code && p == path),
        "expected {code} at {path}, got {found:?}"
    );
    assert!(
        all_codes().contains(&code),
        "{code} is not a documented code"
    );
}

#[track_caller]
fn assert_valid(v: &Value) -> Pack {
    match Pack::parse(&v.to_string()) {
        Ok(p) => p,
        Err(e) => panic!("expected a valid pack, got {:?}", e.problems()),
    }
}

fn table(rows: Value) -> Value {
    json!({"caption": "Values", "columns": ["x", "y"], "rows": rows})
}

/// One task per answer kind, each with a catalogued wrong answer.
fn kinds_pack() -> Value {
    let t = |id: &str, answer: Value, wrong: Value| {
        json!({"id": id, "title": id, "prompt": format!("Prompt {id}"), "hint": format!("Hint {id}"),
               "answer": answer,
               "misconceptions": [{"tag": format!("m-{id}"), "repair": format!("Repair {id}."), "answers": [wrong]}]})
    };
    let opts = |keys: &[&str]| -> Value {
        keys.iter()
            .map(|k| json!({"key": k, "text": format!("Option {k}")}))
            .collect()
    };
    let mut scene_task = t(
        "scene",
        json!({"kind": "scene", "goal": [4, 1]}),
        json!([2, 2]),
    );
    scene_task["scene"] =
        json!({"kind": "line", "params": [0, 0], "table": table(json!([[0, 0], [1, 0]]))});
    json!({
        "schema": 2, "id": "test.kinds", "rev": 3, "locale": "en", "title": "Every kind",
        "goals": ["num", "int", "bool", "choice", "multi", "seq", "expr", "scene"],
        "tasks": [
            t("num", json!({"kind": "numeric", "value": 3.25, "abs_tol": 0.001, "unit": "m"}), json!(2.5)),
            t("int", json!({"kind": "integer", "value": 7}), json!(8)),
            t("bool", json!({"kind": "boolean", "value": true}), json!(false)),
            t("choice", json!({"kind": "choice", "options": opts(&["a", "b", "c"]), "correct": "b"}), json!("a")),
            t("multi", json!({"kind": "multi_select", "options": opts(&["a", "b", "c", "d"]), "correct": ["a", "c"]}), json!(["a"])),
            t("seq", json!({"kind": "sequence", "items": opts(&["x", "y", "z"]), "order": ["z", "x", "y"]}), json!(["x", "y", "z"])),
            t("expr", json!({"kind": "expression", "expr": "2*x+1", "vars": {"x": [-3, 3]}}), json!("x+2")),
            scene_task,
        ]
    })
}

fn tid(s: &str) -> TaskId {
    TaskId::new(s).expect("id")
}

// ------------------------------------------------------------------ compatibility, digests

#[test]
fn schema_1_reference_pack_still_parses_unchanged() {
    let p = Pack::parse(V1).expect("valid");
    assert_eq!(p.schema(), 1);
    assert_eq!(p.scene(), Some(SceneKind::VertexForm));
    assert_eq!(p.goals(), [tid("wide")], "sink tasks are the goals");
    let fixture: Value = serde_json::from_str(V1).expect("json");
    let canonical: Value = serde_json::from_str(&p.canonical_json()).expect("json");
    assert_eq!(canonical, fixture, "schema 1 canonical form is unchanged");
    assert!(
        p.tasks()
            .iter()
            .all(|t| t.misconceptions.is_empty() && t.sources.is_empty())
    );
}

#[test]
fn minimal_pack_round_trips_with_defaults_written_out() {
    let p = assert_valid(&base());
    assert_eq!((p.schema(), p.scene()), (2, None));
    assert_eq!(p.goals(), [tid("b")]);
    let canonical = p.canonical_json();
    assert!(canonical.contains(r#""rel_tol":0.0"#), "{canonical}");
    let again = Pack::parse(&canonical).expect("canonical parses");
    assert_eq!(again, p);
    assert_eq!(again.canonical_json(), canonical);
}

#[test]
fn digest_ignores_formatting_and_key_order_but_not_content() {
    let p = assert_valid(&base());
    let pretty = serde_json::to_string_pretty(&base()).expect("ser");
    assert_eq!(Pack::parse(&pretty).expect("valid").digest(), p.digest());
    // Same content, keys written in another order and defaults spelled out.
    let reordered = r#"{"tasks":[{"answer":{"rel_tol":0,"abs_tol":0.001,"value":3.25,"kind":"numeric"},"hint":"Hint A","prompt":"Prompt A","title":"A","id":"a","requires":[]},
        {"hint":"Hint B","answer":{"value":7,"kind":"integer"},"prompt":"Prompt B","title":"B","requires":["a"],"id":"b","misconceptions":[],"sources":[]}],
        "title":"Test pack","sources":[],"locale":"en","goals":["b"],"rev":1,"id":"test.pack","schema":2}"#;
    assert_eq!(Pack::parse(reordered).expect("valid").digest(), p.digest());
    let mut changed = base();
    changed["tasks"][1]["answer"]["value"] = json!(8);
    assert_ne!(assert_valid(&changed).digest(), p.digest());
}

#[test]
fn every_kind_of_contract_is_accepted() {
    let p = assert_valid(&kinds_pack());
    let kinds: Vec<&str> = p.tasks().iter().map(|t| t.answer.kind_name()).collect();
    assert_eq!(
        kinds,
        [
            "numeric",
            "integer",
            "boolean",
            "choice",
            "multi_select",
            "sequence",
            "expression",
            "line"
        ]
    );
    let again = Pack::parse(&p.canonical_json()).expect("canonical parses");
    assert_eq!(again, p);
}

// ------------------------------------------------------------------ answer contracts

#[test]
fn missing_or_unknown_answer_contracts() {
    let mut v = base();
    v["tasks"][1].as_object_mut().expect("obj").remove("answer");
    assert_issue(&v, "answer_missing", "/tasks/1/answer");
    for kind in ["prose", "free_text", "essay", "html"] {
        assert_issue(
            &with_answer(json!({"kind": kind, "value": 1})),
            "unknown_answer_kind",
            "/tasks/0/answer/kind",
        );
    }
    assert_issue(
        &with_answer(json!({"value": 1})),
        "missing_field",
        "/tasks/0/answer/kind",
    );
    assert_issue(&with_answer(json!("42")), "wrong_type", "/tasks/0/answer");
}

#[test]
fn numeric_contract_bounds() {
    let n = |extra: Value| {
        let mut a = json!({"kind": "numeric", "value": 1});
        for (k, x) in extra.as_object().expect("obj") {
            a[k] = x.clone();
        }
        with_answer(a)
    };
    assert_valid(&n(json!({"abs_tol": 0.5, "rel_tol": 0.01, "unit": "Ω"})));
    assert_issue(
        &n(json!({"abs_tol": -1})),
        "number_out_of_range",
        "/tasks/0/answer/abs_tol",
    );
    assert_issue(
        &n(json!({"rel_tol": 2})),
        "number_out_of_range",
        "/tasks/0/answer/rel_tol",
    );
    assert_issue(
        &n(json!({"value": 1e13})),
        "number_out_of_range",
        "/tasks/0/answer/value",
    );
    assert_issue(
        &n(json!({"value": "3"})),
        "wrong_type",
        "/tasks/0/answer/value",
    );
    assert_issue(
        &n(json!({"unit": ""})),
        "invalid_unit",
        "/tasks/0/answer/unit",
    );
    assert_issue(
        &n(json!({"unit": "x".repeat(17)})),
        "invalid_unit",
        "/tasks/0/answer/unit",
    );
    assert_issue(
        &n(json!({"tolerance": 1})),
        "unknown_field",
        "/tasks/0/answer/tolerance",
    );
}

#[test]
fn integer_and_boolean_contracts() {
    let i = |v: Value| with_answer(json!({"kind": "integer", "value": v}));
    assert_valid(&i(json!(-9007199254740992i64)));
    assert_issue(&i(json!(1.5)), "not_an_integer", "/tasks/0/answer/value");
    assert_issue(
        &i(json!(1u64 << 60)),
        "number_out_of_range",
        "/tasks/0/answer/value",
    );
    assert_issue(&i(json!(true)), "wrong_type", "/tasks/0/answer/value");
    assert_issue(
        &with_answer(json!({"kind": "boolean", "value": "true"})),
        "wrong_type",
        "/tasks/0/answer/value",
    );
}

#[test]
fn choice_contract_rules() {
    let c = |options: Value, correct: Value| {
        with_answer(json!({"kind": "choice", "options": options, "correct": correct}))
    };
    let o = |k: &str| json!({"key": k, "text": format!("Option {k}")});
    assert_valid(&c(json!([o("a"), o("b")]), json!("a")));
    assert_issue(
        &c(json!([o("a")]), json!("a")),
        "too_few_items",
        "/tasks/0/answer/options",
    );
    let many: Vec<Value> = (0..13).map(|i| o(&format!("k{i}"))).collect();
    assert_issue(
        &c(json!(many), json!("k0")),
        "too_many_items",
        "/tasks/0/answer/options",
    );
    assert_issue(
        &c(json!([o("a"), o("a")]), json!("a")),
        "duplicate_key",
        "/tasks/0/answer/options/1/key",
    );
    assert_issue(
        &c(json!([o("a b"), o("b")]), json!("b")),
        "invalid_key",
        "/tasks/0/answer/options/0/key",
    );
    assert_issue(
        &c(json!([o("a"), o("b")]), json!("z")),
        "unknown_key",
        "/tasks/0/answer/correct",
    );
    assert_issue(
        &c(json!([o("a"), {"key": "b", "text": " "}]), json!("a")),
        "empty_text",
        "/tasks/0/answer/options/1/text",
    );
    assert_issue(
        &c(
            json!([o("a"), {"key": "b", "text": "x".repeat(301)}]),
            json!("a"),
        ),
        "text_too_long",
        "/tasks/0/answer/options/1/text",
    );
}

#[test]
fn multi_select_and_sequence_rules() {
    let o = |k: &str| json!({"key": k, "text": format!("Option {k}")});
    let m = |correct: Value| {
        with_answer(
            json!({"kind": "multi_select", "options": [o("a"), o("b"), o("c")], "correct": correct}),
        )
    };
    assert_valid(&m(json!(["a", "c"])));
    assert_issue(&m(json!([])), "too_few_items", "/tasks/0/answer/correct");
    assert_issue(
        &m(json!(["a", "a"])),
        "duplicate_key",
        "/tasks/0/answer/correct/1",
    );
    assert_issue(
        &m(json!(["a", "q"])),
        "unknown_key",
        "/tasks/0/answer/correct/1",
    );
    let s = |order: Value| {
        with_answer(json!({"kind": "sequence", "items": [o("a"), o("b"), o("c")], "order": order}))
    };
    assert_valid(&s(json!(["c", "a", "b"])));
    assert_issue(
        &s(json!(["c", "a"])),
        "not_a_permutation",
        "/tasks/0/answer/order",
    );
    assert_issue(
        &s(json!(["c", "a", "a"])),
        "duplicate_key",
        "/tasks/0/answer/order/2",
    );
    assert_issue(
        &s(json!(["c", "a", "z"])),
        "unknown_key",
        "/tasks/0/answer/order/2",
    );
}

#[test]
fn expression_contract_rules() {
    let e = |expr: &str, vars: Value| {
        with_answer(json!({"kind": "expression", "expr": expr, "vars": vars}))
    };
    let x = json!({"x": [-3, 3]});
    assert_valid(&e("2x + sin(pi*x)/3", x.clone()));
    assert_valid(&e("a*b+c", json!({"a": [0, 1], "b": [1, 2], "c": [-1, 0]})));
    for bad in [
        "x; drop table",
        "x = 1",
        "\"x\"",
        "x[0]",
        "{x}",
        "`x`",
        "x, y",
        "<b>x</b>",
    ] {
        assert_issue(
            &e(bad, x.clone()),
            "expr_forbidden_token",
            "/tasks/0/answer/expr",
        );
    }
    for bad in ["eval(x)", "fetch(x)", "window", "process", "y+1", "exp2(x)"] {
        assert_issue(
            &e(bad, x.clone()),
            "expr_unknown_name",
            "/tasks/0/answer/expr",
        );
    }
    assert_issue(&e("(x+1", x.clone()), "expr_syntax", "/tasks/0/answer/expr");
    assert_issue(&e("", x.clone()), "expr_empty", "/tasks/0/answer/expr");
    assert_issue(
        &e(&"x+".repeat(120), x.clone()),
        "expr_too_long",
        "/tasks/0/answer/expr",
    );
    assert_issue(
        &e(&format!("{}x{}", "(".repeat(30), ")".repeat(30)), x.clone()),
        "expr_too_deep",
        "/tasks/0/answer/expr",
    );
    assert_issue(
        &e("x", json!({"pi": [0, 1]})),
        "invalid_variable",
        "/tasks/0/answer/vars/pi",
    );
    assert_issue(
        &e("x", json!({"x": [3, 1]})),
        "range_invalid",
        "/tasks/0/answer/vars/x",
    );
    assert_issue(
        &e("x", json!({"x": [0, 1e7]})),
        "number_out_of_range",
        "/tasks/0/answer/vars/x/1",
    );
    assert_issue(&e("x", json!({})), "too_few_items", "/tasks/0/answer/vars");
    assert_issue(
        &e(
            "a",
            json!({"a": [0, 1], "b": [0, 1], "c": [0, 1], "d": [0, 1]}),
        ),
        "too_many_items",
        "/tasks/0/answer/vars",
    );
    assert_issue(
        &e("sqrt(x)", json!({"x": [-10, -1]})),
        "expr_undefined_on_domain",
        "/tasks/0/answer/expr",
    );
    let mut s = e("x", x.clone());
    s["tasks"][0]["answer"]["samples"] = json!(2);
    assert_issue(&s, "number_out_of_range", "/tasks/0/answer/samples");
}

// ------------------------------------------------------------------ scenes and tables

#[test]
fn scene_kinds_are_a_closed_set() {
    for kind in ["html", "iframe", "svg", "script", "shell", "3d"] {
        assert_issue(
            &with_scene(json!({"kind": kind, "table": table(json!([[0, 0]]))})),
            "unknown_scene",
            "/tasks/0/scene/kind",
        );
    }
    assert_issue(
        &with_scene(json!({"table": table(json!([[0, 0]]))})),
        "missing_field",
        "/tasks/0/scene/kind",
    );
    // Every model kind, function_plot and table_only are accepted.
    for kind in SceneKind::ALL {
        let params: Vec<i32> = kind.params().iter().map(|p| p.min.max(0)).collect();
        let s = SceneState::new(kind, &params).expect("valid");
        let rows: Vec<Value> = s
            .table()
            .iter()
            .take(3)
            .map(|(x, y)| json!([x, y]))
            .collect();
        assert_valid(&with_scene(
            json!({"kind": kind.name(), "params": params, "table": table(json!(rows))}),
        ));
    }
    assert_valid(&with_scene(
        json!({"kind": "function_plot", "expr": "x^2", "x": [-2, 2], "y": [0, 4], "table": table(json!([[1, 1]]))}),
    ));
    assert_valid(&with_scene(
        json!({"kind": "table_only", "table": {"caption": "Facts", "columns": ["name", "value"], "rows": [["a", 1], ["b", "two"]]}}),
    ));
}

#[test]
fn model_scene_parameters_are_bounded() {
    let s = |params: Value| {
        with_scene(
            json!({"kind": "vertex_form", "params": params, "table": table(json!([[0, 0]]))}),
        )
    };
    assert_valid(&s(json!([2, 0, 0])));
    assert_issue(
        &s(json!([7, 0, 0])),
        "param_out_of_range",
        "/tasks/0/scene/params",
    );
    assert_issue(
        &s(json!([2, 0, -4])),
        "param_out_of_range",
        "/tasks/0/scene/params",
    );
    assert_issue(
        &s(json!([2, 0.5, 0])),
        "param_not_integer",
        "/tasks/0/scene/params",
    );
    assert_issue(&s(json!([2, 0])), "scene_arity", "/tasks/0/scene/params");
    assert_issue(
        &s(json!([2, "0", 0])),
        "wrong_type",
        "/tasks/0/scene/params/1",
    );
    assert_issue(
        &s(json!([2, 1e300, 0])),
        "param_out_of_range",
        "/tasks/0/scene/params",
    );
}

#[test]
fn every_scene_needs_its_table_and_the_table_is_recomputed() {
    assert_issue(
        &with_scene(json!({"kind": "unit_circle", "params": [30]})),
        "table_missing",
        "/tasks/0/scene/table",
    );
    assert_issue(
        &with_scene(json!({"kind": "table_only"})),
        "table_missing",
        "/tasks/0/scene/table",
    );
    assert_issue(
        &with_scene(json!({"kind": "function_plot", "expr": "x", "x": [0, 1], "y": [0, 1]})),
        "table_missing",
        "/tasks/0/scene/table",
    );
    // A wrong row is refused with the measured value.
    let v = with_scene(
        json!({"kind": "unit_circle", "params": [30], "table": table(json!([[30, 0.5], [90, 0.9]]))}),
    );
    assert_issue(&v, "table_mismatch", "/tasks/0/scene/table/rows/1/1");
    match Pack::parse(&v.to_string()) {
        Err(PackError::Invalid { issues }) => assert!(issues.iter().any(|i| matches!(
            i.kind,
            IssueKind::TableMismatch { row: 1, found, computed, .. } if found == 0.9 && computed == 1.0
        ))),
        other => panic!("{other:?}"),
    }
    // Three-decimal rounding passes.
    assert_valid(&with_scene(
        json!({"kind": "unit_circle", "params": [0], "table": table(json!([[45, 0.707], [60, 0.866]]))}),
    ));
    assert_issue(
        &with_scene(
            json!({"kind": "function_plot", "expr": "2x", "x": [0, 3], "y": [0, 6], "table": table(json!([[1, 2], [2, 5]]))}),
        ),
        "table_mismatch",
        "/tasks/0/scene/table/rows/1/1",
    );
    assert_issue(
        &with_scene(
            json!({"kind": "function_plot", "expr": "2x", "x": [0, 3], "y": [0, 6], "table": table(json!([[4, 8]]))}),
        ),
        "table_input_invalid",
        "/tasks/0/scene/table/rows/0/0",
    );
    assert_issue(
        &with_scene(
            json!({"kind": "function_plot", "expr": "1/x", "x": [-1, 1], "y": [-5, 5], "table": table(json!([[0, 0]]))}),
        ),
        "table_input_invalid",
        "/tasks/0/scene/table/rows/0/0",
    );
    assert_issue(
        &with_scene(json!({"kind": "halving", "params": [0], "table": table(json!([[2.5, 11]]))})),
        "table_input_invalid",
        "/tasks/0/scene/table/rows/0/0",
    );
}

#[test]
fn table_shape_and_cell_rules() {
    let model = |t: Value| with_scene(json!({"kind": "ohm", "params": [0], "table": t}));
    assert_issue(
        &model(json!({"caption": "c", "columns": ["U", "I", "R"], "rows": [[0, 0, 4]]})),
        "table_shape",
        "/tasks/0/scene/table/columns",
    );
    assert_issue(
        &model(table(json!([[0, 0, 1]]))),
        "table_shape",
        "/tasks/0/scene/table/rows/0",
    );
    assert_issue(
        &model(table(json!([["zero", 0]]))),
        "wrong_type",
        "/tasks/0/scene/table/rows/0/0",
    );
    assert_issue(
        &model(table(json!([]))),
        "too_few_items",
        "/tasks/0/scene/table/rows",
    );
    let rows: Vec<Value> = (0..51)
        .map(|i| json!([i % 17, f64::from(i % 17) / 4.0]))
        .collect();
    assert_issue(
        &model(table(json!(rows))),
        "too_many_items",
        "/tasks/0/scene/table/rows",
    );
    assert_issue(
        &model(json!({"columns": ["U", "I"], "rows": [[0, 0]]})),
        "missing_field",
        "/tasks/0/scene/table/caption",
    );
    let only = |rows: Value| {
        with_scene(
            json!({"kind": "table_only", "table": {"caption": "c", "columns": ["a", "b"], "rows": rows}}),
        )
    };
    assert_issue(
        &only(json!([["x".repeat(81), 1]])),
        "text_too_long",
        "/tasks/0/scene/table/rows/0/0",
    );
    assert_issue(
        &only(json!([[{"script": "x"}, 1]])),
        "wrong_type",
        "/tasks/0/scene/table/rows/0/0",
    );
    assert_issue(
        &only(json!([[1e13, 1]])),
        "number_out_of_range",
        "/tasks/0/scene/table/rows/0/0",
    );
    assert_issue(
        &with_scene(
            json!({"kind": "function_plot", "expr": "x", "x": [1, 1], "y": [0, 1], "table": table(json!([[1, 1]]))}),
        ),
        "range_invalid",
        "/tasks/0/scene/x",
    );
    assert_issue(
        &with_scene(
            json!({"kind": "function_plot", "expr": "alert(x)", "x": [0, 1], "y": [0, 1], "table": table(json!([[1, 1]]))}),
        ),
        "expr_unknown_name",
        "/tasks/0/scene/expr",
    );
}

#[test]
fn scene_answers_need_a_matching_model_scene() {
    let mut v = with_answer(json!({"kind": "scene", "goal": [90]}));
    assert_issue(&v, "scene_answer_mismatch", "/tasks/0/answer");
    v["tasks"][0]["scene"] = json!({"kind": "table_only", "table": table(json!([[0, 0]]))});
    assert_issue(&v, "scene_answer_mismatch", "/tasks/0/answer");
    v["tasks"][0]["scene"] =
        json!({"kind": "unit_circle", "params": [90], "table": table(json!([[0, 0]]))});
    assert_issue(&v, "start_equals_goal", "/tasks/0/answer/goal");
    v["tasks"][0]["scene"]["params"] = json!([0]);
    assert_valid(&v);
    v["tasks"][0]["answer"]["goal"] = json!([400]);
    assert_issue(&v, "param_out_of_range", "/tasks/0/answer/goal");
    let mut p = with_answer(json!({"kind": "scene", "goal": [0, 1, 1]}));
    p["tasks"][0]["scene"] =
        json!({"kind": "vertex_form", "params": [2, 0, 0], "table": table(json!([[1, 1]]))});
    assert_issue(&p, "degenerate_goal", "/tasks/0/answer/goal");
}

// ------------------------------------------------------------------ misconceptions, sources

#[test]
fn misconception_rules() {
    let m = |list: Value| {
        let mut v = base();
        v["tasks"][0]["misconceptions"] = list;
        v
    };
    let p = assert_valid(&m(
        json!([{"tag": "e-for-pi", "repair": "The value is 3.25.", "answers": [2.5]}]),
    ));
    let task = &p.tasks()[0];
    assert_eq!(
        task.diagnose(&Answer::Numeric { value: 2.5004 })
            .map(|m| m.tag.as_str()),
        Some("e-for-pi")
    );
    assert_eq!(task.diagnose(&Answer::Numeric { value: 1.0 }), None);
    assert_issue(
        &m(json!([{"tag": "a", "repair": "R."}, {"tag": "a", "repair": "R."}])),
        "duplicate_misconception",
        "/tasks/0/misconceptions/1/tag",
    );
    assert_issue(
        &m(json!([{"tag": "x", "repair": "R.", "answers": [3.2504]}])),
        "misconception_answer_correct",
        "/tasks/0/misconceptions/0/answers/0",
    );
    assert_issue(
        &m(json!([{"tag": "x", "repair": "R.", "answers": ["pi"]}])),
        "wrong_type",
        "/tasks/0/misconceptions/0/answers/0",
    );
    assert_issue(
        &m(json!([{"tag": "not a tag", "repair": "R."}])),
        "invalid_id",
        "/tasks/0/misconceptions/0/tag",
    );
    assert_issue(
        &m(json!([{"tag": "x", "repair": ""}])),
        "empty_text",
        "/tasks/0/misconceptions/0/repair",
    );
    let many: Vec<Value> = (0..9)
        .map(|i| json!({"tag": format!("t{i}"), "repair": "R."}))
        .collect();
    assert_issue(&m(json!(many)), "too_many_items", "/tasks/0/misconceptions");
    // An answer the contract cannot grade (unknown option key).
    let mut c = with_answer(
        json!({"kind": "choice", "options": [{"key": "a", "text": "A"}, {"key": "b", "text": "B"}], "correct": "a"}),
    );
    c["tasks"][0]["misconceptions"] = json!([{"tag": "x", "repair": "R.", "answers": ["zz"]}]);
    assert_issue(
        &c,
        "misconception_answer_invalid",
        "/tasks/0/misconceptions/0/answers/0",
    );
    let mut e = with_answer(json!({"kind": "expression", "expr": "2x", "vars": {"x": [0, 1]}}));
    e["tasks"][0]["misconceptions"] = json!([{"tag": "x", "repair": "R.", "answers": ["x+x"]}]);
    assert_issue(
        &e,
        "misconception_answer_correct",
        "/tasks/0/misconceptions/0/answers/0",
    );
    e["tasks"][0]["misconceptions"] =
        json!([{"tag": "x", "repair": "R.", "answers": ["import(x)"]}]);
    assert_issue(
        &e,
        "misconception_answer_invalid",
        "/tasks/0/misconceptions/0/answers/0",
    );
}

#[test]
fn sources_resolve_to_excerpts_with_locations() {
    let src = json!([{"id": "notes", "title": "Lecture notes", "excerpts": [
        {"id": "e1", "text": "The sine is the height of the point.", "location": {"pages": [3, 5]}},
        {"id": "e2", "text": "Second excerpt.", "location": {"lines": [10, 20]}},
        {"id": "e3", "text": "Third excerpt.", "location": {"section": "Unit circle"}}
    ]}]);
    let with_refs = |refs: Value| {
        let mut v = base();
        v["sources"] = src.clone();
        v["tasks"][0]["sources"] = refs;
        v
    };
    let p = assert_valid(&with_refs(
        json!([{"excerpt": "e1", "location": {"pages": [4, 4]}}, {"excerpt": "e3"}]),
    ));
    assert_eq!(p.sources().len(), 1);
    assert_eq!(p.excerpt("e2").map(|(s, _)| s.id.as_str()), Some("notes"));
    assert_eq!(p.tasks()[0].sources.len(), 2);
    assert_issue(
        &with_refs(json!([{"excerpt": "e9"}])),
        "unknown_excerpt",
        "/tasks/0/sources/0/excerpt",
    );
    assert_issue(
        &with_refs(json!([{"excerpt": "e1", "location": {"pages": [2, 4]}}])),
        "location_outside_excerpt",
        "/tasks/0/sources/0/location",
    );
    assert_issue(
        &with_refs(json!([{"excerpt": "e2", "location": {"pages": [10, 12]}}])),
        "location_outside_excerpt",
        "/tasks/0/sources/0/location",
    );
    assert_issue(
        &with_refs(json!([{"excerpt": "e1", "location": {"pages": [5, 2]}}])),
        "invalid_location",
        "/tasks/0/sources/0/location",
    );
    assert_issue(
        &with_refs(json!([{"excerpt": "e1", "location": {"page": 3}}])),
        "invalid_location",
        "/tasks/0/sources/0/location",
    );
    assert_issue(
        &with_refs(json!([{"excerpt": "e1", "location": {"pages": [0, 1]}}])),
        "invalid_location",
        "/tasks/0/sources/0/location",
    );
    assert_issue(
        &with_refs(json!([{"excerpt": "e1", "url": "https://x"}])),
        "unknown_field",
        "/tasks/0/sources/0/url",
    );
    let mut dup = base();
    dup["sources"] = json!([
        {"id": "s", "title": "S", "excerpts": [{"id": "e", "text": "T", "location": {"pages": [1, 1]}}]},
        {"id": "s", "title": "S2", "excerpts": [{"id": "e", "text": "T", "location": {"lines": [1, 2]}}]}
    ]);
    assert_issue(&dup, "duplicate_source", "/sources/1/id");
    assert_issue(&dup, "duplicate_excerpt", "/sources/1/excerpts/0/id");
    let mut empty = base();
    empty["sources"] = json!([{"id": "s", "title": "S", "excerpts": []}]);
    assert_issue(&empty, "too_few_items", "/sources/0/excerpts");
}

// ------------------------------------------------------------------ prerequisite graph

#[test]
fn prerequisite_graph_rules() {
    // Order is free in schema 2: a task may require a later one.
    let mut v = base();
    v["tasks"].as_array_mut().expect("array").swap(0, 1);
    assert_valid(&v);

    let mut cycle = base();
    cycle["tasks"][0]["requires"] = json!(["b"]);
    assert_issue(&cycle, "prerequisite_cycle", "/tasks/0/requires");
    assert_issue(&cycle, "goal_unreachable", "/goals/0");
    match Pack::parse(&cycle.to_string()) {
        Err(PackError::Invalid { issues }) => assert!(issues.iter().any(|i| matches!(
            &i.kind,
            IssueKind::PrerequisiteCycle { tasks } if tasks == &["a", "b"]
        ))),
        other => panic!("{other:?}"),
    }

    let mut missing = base();
    missing["tasks"][1]["requires"] = json!(["a", "ghost"]);
    assert_issue(&missing, "unknown_prerequisite", "/tasks/1/requires/1");
    assert_issue(&missing, "goal_unreachable", "/goals/0");

    let mut orphan = base();
    orphan["tasks"][1]["requires"] = json!([]);
    assert_issue(&orphan, "orphan_task", "/tasks/0");

    let mut goals = base();
    goals["goals"] = json!(["b", "nope", "b"]);
    assert_issue(&goals, "unknown_goal", "/goals/1");
    assert_issue(&goals, "duplicate_goal", "/goals/2");
    goals["goals"] = json!([]);
    assert_issue(&goals, "no_goals", "/goals");

    let mut selfreq = base();
    selfreq["tasks"][1]["requires"] = json!(["a", "b", "a"]);
    assert_issue(&selfreq, "self_prerequisite", "/tasks/1/requires/1");
    assert_issue(&selfreq, "duplicate_prerequisite", "/tasks/1/requires/2");

    let mut dup = base();
    dup["tasks"][1]["id"] = json!("a");
    dup["goals"] = json!(["a"]);
    assert_issue(&dup, "duplicate_task", "/tasks/1/id");
}

// ------------------------------------------------------------------ structure, limits, reports

#[test]
fn unknown_and_missing_fields_are_reported_with_paths() {
    let mut v = base();
    v["onload"] = json!("x");
    v["tasks"][0]["script"] = json!("alert(1)");
    v["tasks"][0]["answer"]["eval"] = json!("1");
    v["tasks"][1].as_object_mut().expect("obj").remove("hint");
    v.as_object_mut().expect("obj").remove("locale");
    assert_issue(&v, "unknown_field", "/onload");
    assert_issue(&v, "unknown_field", "/tasks/0/script");
    assert_issue(&v, "unknown_field", "/tasks/0/answer/eval");
    assert_issue(&v, "missing_field", "/tasks/1/hint");
    assert_issue(&v, "missing_field", "/locale");
    // Keys with "/" or "~" are escaped in the pointer (RFC 6901).
    let mut odd = base();
    odd["a/b~c"] = json!(1);
    assert_issue(&odd, "unknown_field", "/a~1b~0c");
}

#[test]
fn all_issues_are_collected_at_once() {
    let mut v = base();
    v["rev"] = json!(0);
    v["locale"] = json!("English");
    v["tasks"][0]["answer"]["abs_tol"] = json!(-1);
    v["tasks"][1]["answer"]["value"] = json!(0.5);
    v["tasks"][1]["title"] = json!("");
    let found = problems(&v);
    let codes: Vec<&str> = found.iter().map(|(c, _)| c.as_str()).collect();
    for want in [
        "zero_revision",
        "invalid_locale",
        "number_out_of_range",
        "not_an_integer",
        "empty_text",
    ] {
        assert!(codes.contains(&want), "{want} missing from {found:?}");
    }
    assert_eq!(found.len(), 5, "{found:?}");
}

#[test]
fn issue_count_is_capped() {
    let mut v = base();
    for i in 0..600 {
        v["tasks"][0][format!("junk{i}")] = json!(i);
    }
    let found = problems(&v);
    assert_eq!(found.len(), 501, "500 issues and one too_many_issues");
    assert_eq!(
        found.last().map(|(c, _)| c.as_str()),
        Some("too_many_issues")
    );
}

#[test]
fn task_and_pack_limits() {
    let mut v = base();
    let tasks: Vec<Value> = (0..101)
        .map(|i| json!({"id": format!("t{i}"), "title": "T", "prompt": "P", "hint": "H", "answer": {"kind": "boolean", "value": true}}))
        .collect();
    v["tasks"] = json!(tasks);
    v["goals"] = json!(["t0"]);
    assert_issue(&v, "too_many_tasks", "/tasks");
    v["tasks"] = json!([]);
    assert_issue(&v, "no_tasks", "/tasks");
    let mut r = base();
    r["tasks"][1]["requires"] = json!((0..17).map(|i| format!("r{i}")).collect::<Vec<_>>());
    assert_issue(&r, "too_many_items", "/tasks/1/requires");
    let mut t = base();
    t["tasks"][0]["prompt"] = json!("p".repeat(2001));
    assert_issue(&t, "text_too_long", "/tasks/0/prompt");
    t["tasks"][0]["prompt"] = json!("bell \u{7}");
    assert_issue(&t, "control_character", "/tasks/0/prompt");
    let mut rev = base();
    rev["rev"] = json!(1u64 << 33);
    assert_issue(&rev, "number_out_of_range", "/rev");
}

#[test]
fn report_serializes_codes_and_paths() {
    let mut v = base();
    v["tasks"][0]["answer"]["kind"] = json!("prose");
    let r = Pack::check(&v.to_string());
    let j = serde_json::to_value(&r).expect("ser");
    assert_eq!(j["valid"], json!(false));
    assert_eq!(j["schema"], json!(2));
    assert_eq!(j["problems"][0]["code"], json!("unknown_answer_kind"));
    assert_eq!(j["problems"][0]["path"], json!("/tasks/0/answer/kind"));
    assert!(
        j["problems"][0]["message"]
            .as_str()
            .is_some_and(|m| m.contains("prose"))
    );
    let ok = serde_json::to_value(Pack::check(&base().to_string())).expect("ser");
    assert_eq!(ok["valid"], json!(true));
    assert_eq!(ok["digest"].as_str().map(str::len), Some(64));
    // PackIssue carries its code in the structured error too.
    let Err(e) = Pack::parse(&v.to_string()) else {
        panic!("invalid")
    };
    let j = serde_json::to_value(&e).expect("ser");
    assert_eq!(j["error"], json!("invalid"));
    assert_eq!(j["issues"][0]["code"], json!("unknown_answer_kind"));
    assert_eq!(j["issues"][0]["path"], json!("/tasks/0/answer/kind"));
}

// ------------------------------------------------------------------ sessions and assessments

fn begin(p: &Pack, task: &str, mode: Mode) -> Session {
    Session::begin(SessionId::new("s").expect("id"), p, &tid(task), mode, 11).expect("session")
}

fn submit(s: &mut Session, n: u32, a: Answer) -> atlas_core::session::Receipt {
    s.submit(
        ClientEventId::new(format!("e{n}")).expect("id"),
        a,
        AttemptId::new(format!("a{n}")).expect("id"),
        UtcMillis(i64::from(n)),
    )
    .expect("graded")
    .receipt
}

#[test]
fn sessions_grade_every_kind_with_misconception_repair() {
    let p = assert_valid(&kinds_pack());
    for task in p.tasks() {
        let mut s = begin(&p, task.id.as_str(), Mode::Guided);
        let wrong = task.misconceptions[0].answers[0].clone();
        let r = submit(&mut s, 1, wrong);
        assert_eq!(r.correct, Some(false), "{}", task.id);
        let repair = r.misconception.expect("catalogued");
        assert_eq!(repair.tag, format!("m-{}", task.id));
        assert_eq!(repair.repair, format!("Repair {}.", task.id));
        let r = submit(&mut s, 2, task.answer.solution());
        assert_eq!(
            (r.correct, r.misconception),
            (Some(true), None),
            "{}",
            task.id
        );
        // Snapshots keep and re-check the diagnosis.
        let back: Session =
            serde_json::from_str(&serde_json::to_string(&s).expect("ser")).expect("restore");
        assert_eq!(back, s);
        assert_eq!(back.verify_against(&p), Ok(()));
    }
}

#[test]
fn equivalent_answers_are_accepted() {
    let p = assert_valid(&kinds_pack());
    let check = |task: &str, a: Answer| {
        let mut s = begin(&p, task, Mode::Solo);
        submit(&mut s, 1, a).correct
    };
    assert_eq!(check("num", Answer::Numeric { value: 3.2505 }), Some(true));
    assert_eq!(check("num", Answer::Numeric { value: 3.252 }), Some(false));
    assert_eq!(
        check(
            "expr",
            Answer::Expression {
                text: "1 + x + x".into()
            }
        ),
        Some(true)
    );
    assert_eq!(
        check(
            "multi",
            Answer::MultiSelect {
                keys: vec!["c".into(), "a".into()]
            }
        ),
        Some(true)
    );
    let mut s = begin(&p, "seq", Mode::Guided);
    let r = submit(
        &mut s,
        1,
        Answer::Sequence {
            keys: vec!["z".into(), "y".into(), "x".into()],
        },
    );
    assert_eq!(r.feedback, Some(Feedback::CheckPosition { position: 2 }));
    assert_eq!(r.misconception, None, "not a catalogued answer");
    // Ungradable input is an error, records nothing.
    let mut s = begin(&p, "expr", Mode::Guided);
    let e = s
        .submit(
            ClientEventId::new("e1").expect("id"),
            Answer::Expression {
                text: "x; 1".into(),
            },
            AttemptId::new("a1").expect("id"),
            UtcMillis(1),
        )
        .expect_err("unreadable");
    assert!(matches!(e, SessionError::InvalidAnswer { .. }));
    assert!(s.attempts().is_empty());
}

#[test]
fn exam_withholds_misconceptions() {
    let p = assert_valid(&kinds_pack());
    let mut s = begin(&p, "int", Mode::Exam);
    let r = submit(&mut s, 1, Answer::Integer { value: 8 });
    assert_eq!((r.correct, r.feedback, r.misconception), (None, None, None));
    assert_eq!(
        s.attempts()[0].misconception.as_deref(),
        Some("m-int"),
        "stored for after the exam"
    );
}

#[test]
fn forged_diagnosis_in_a_snapshot_is_refused() {
    let p = assert_valid(&kinds_pack());
    let mut s = begin(&p, "int", Mode::Guided);
    submit(&mut s, 1, Answer::Integer { value: 8 });
    let mut j = serde_json::to_value(&s).expect("ser");
    j["attempts"][0]["misconception"] = Value::Null;
    assert!(serde_json::from_value::<Session>(j).is_err());
    let mut j = serde_json::to_value(&s).expect("ser");
    j["task"]["misconceptions"][0]["answers"][0]["value"] = json!(7);
    assert!(
        serde_json::from_value::<Session>(j).is_err(),
        "a correct answer catalogued as wrong"
    );
}

#[test]
fn views_never_contain_the_key() {
    let p = assert_valid(&kinds_pack());
    for task in p.tasks() {
        let s = begin(&p, task.id.as_str(), Mode::Guided);
        let view = serde_json::to_string(&s.view()).expect("ser");
        let tview = serde_json::to_string(&s.task_view()).expect("ser");
        for text in [&view, &tview] {
            assert!(
                !text.contains("\"correct\"")
                    && !text.contains("\"order\"")
                    && !text.contains("\"goal\""),
                "{text}"
            );
            assert!(
                !text.contains("3.25")
                    && !text.contains("2*x+1")
                    && !text.contains("misconceptions"),
                "{text}"
            );
            assert!(
                !text.contains("Hint "),
                "hints are recorded before they are shown: {text}"
            );
        }
    }
    let s = begin(&p, "num", Mode::Guided);
    assert_eq!(
        s.view().input,
        InputSpec::Numeric {
            unit: Some("m".into())
        }
    );
    assert_eq!(s.view().scene, None);
    let s = begin(&p, "scene", Mode::Guided);
    assert!(s.view().scene.is_some() && s.task_view().scene.is_some());
}

#[test]
fn hints_and_drafts_on_tasks_without_a_scene() {
    let p = assert_valid(&kinds_pack());
    let mut s = begin(&p, "choice", Mode::Guided);
    // No scene to point at: the first level is the principle, not an empty focus.
    let ev = |e: &str| ClientEventId::new(e).expect("id");
    let first = s.hint(ev("h1"), UtcMillis(1), false).expect("granted");
    assert_eq!(first.level, HintLevel::Principle);
    // The solution is the verified answer, after the offer and the confirmation.
    assert_eq!(
        s.hint(ev("h2"), UtcMillis(2), false),
        Err(SessionError::SolutionNeedsConfirmation)
    );
    s.offer_solution(false).expect("lower levels shown");
    assert_eq!(
        s.confirm_solution(ev("h3"), UtcMillis(3), false)
            .map(|h| h.content),
        Ok(HintContent::Answer {
            answer: Answer::Key { key: "b".into() },
            steps: vec![],
        })
    );
    let line = SceneState::new(SceneKind::Line, &[1, 1]).expect("valid");
    assert_eq!(
        s.save_draft(1, line.clone()),
        Err(SessionError::DraftKindMismatch)
    );
    let mut s = begin(&p, "scene", Mode::Guided);
    assert_eq!(s.save_draft(1, line), Ok(()));
    assert_eq!(
        s.hint(ev("h1"), UtcMillis(1), false).map(|h| h.content),
        Ok(HintContent::Focus {
            param: Some("m2".into()),
            text: None,
        })
    );
}

#[test]
fn assessments_run_on_every_contract() {
    let p = assert_valid(&kinds_pack());
    let items = items_from_pack(&p);
    let mut run = AssessmentRun::start(
        RunId::new("r").expect("id"),
        AssessmentKind::Exam,
        items,
        5,
        UtcMillis(0),
    )
    .expect("run");
    while let Some(item) = run.current() {
        let id = run.order()[item.index].clone();
        let task = p.task(&id).expect("task");
        assert_eq!(item.answer_kind, task.answer.kind_name());
        assert_eq!(item.input, task.answer.input(5 ^ item.index as u64));
        run.submit(task.answer.solution()).expect("graded");
    }
    let result = run.finish(UtcMillis(1)).expect("finished");
    assert!(result.items.iter().all(|i| i.correct));
}

// ------------------------------------------------------------------ review 01b regressions

#[test]
fn integer_bounds_hold_at_i64_min_and_max() {
    // Security 1 / correctness 1: i64::MIN.abs() overflowed (panic in debug, pass in release).
    for v in [i64::MIN, i64::MAX, i64::MIN + 1] {
        assert_issue(
            &with_answer(json!({"kind": "integer", "value": v})),
            "number_out_of_range",
            "/tasks/0/answer/value",
        );
        assert!(Answer::Integer { value: v }.validate().is_err(), "{v}");
        assert!(
            atlas_core::answer::Expected::Integer { value: v }
                .validate()
                .is_err(),
            "{v}"
        );
    }
    let mut v = base();
    v["rev"] = json!(i64::MIN);
    assert_issue(&v, "number_out_of_range", "/rev");
}

#[test]
fn check_refuses_oversized_text_before_parsing() {
    // Security 2 / correctness 3: limits come first, the schema of a refused text is unknown.
    let mut v = base();
    v["tasks"][0]["prompt"] = json!("x".repeat(atlas_core::limits::MAX_PACK_BYTES));
    let r = Pack::check(&v.to_string());
    assert_eq!((r.valid, r.schema), (false, None));
    assert_eq!(r.problems.len(), 1);
    assert_eq!(r.problems[0].code, "too_large");
}

#[test]
fn paths_keep_long_and_escaped_keys_whole() {
    // Correctness 2: a long unknown field name was truncated in the pointer.
    let long = "k".repeat(300);
    for name in [long.as_str(), "a/b~c", "€uro"] {
        let mut v = base();
        v[name] = json!(1);
        let r = Pack::check(&v.to_string());
        assert_eq!(r.problems.len(), 1);
        assert_eq!(r.problems[0].code, "unknown_field");
        assert_eq!(v.pointer(&r.problems[0].path), Some(&json!(1)), "{name}");
    }
    let mut e = with_answer(json!({"kind": "expression", "expr": "x", "vars": {"x": [0, 1]}}));
    e["tasks"][0]["answer"]["vars"][long.as_str()] = json!([0, 1]);
    let r = Pack::check(&e.to_string());
    assert!(
        r.problems
            .iter()
            .any(|p| p.code == "invalid_variable" && e.pointer(&p.path).is_some())
    );
}

#[test]
fn delayed_transfer_refuses_guessable_items() {
    // Security 3: a choice could be guessed and count as delayed-transfer evidence.
    let p = assert_valid(&kinds_pack());
    let items = items_from_pack(&p);
    let start = |kind, items| {
        AssessmentRun::start(RunId::new("r").expect("id"), kind, items, 1, UtcMillis(0))
    };
    let e = start(AssessmentKind::DelayedTransfer, items.clone()).expect_err("guessable");
    assert!(
        matches!(
            e,
            atlas_core::assessment::AssessmentError::GuessableItem { .. }
        ),
        "{e:?}"
    );
    let produced: Vec<_> = items
        .iter()
        .filter(|i| !i.expected.is_guessable())
        .cloned()
        .collect();
    let kinds: Vec<&str> = produced.iter().map(|i| i.expected.kind_name()).collect();
    assert_eq!(kinds, ["numeric", "integer", "expression", "line"]);
    assert!(start(AssessmentKind::DelayedTransfer, produced).is_ok());
    assert!(
        start(AssessmentKind::Exam, items).is_ok(),
        "other kinds keep every contract"
    );
}

#[test]
fn multi_select_replay_ignores_key_order() {
    // Security 5: the same set in another order conflicted instead of replaying.
    let p = assert_valid(&kinds_pack());
    let mut s = begin(&p, "multi", Mode::Guided);
    let event = || ClientEventId::new("e1").expect("id");
    let first = s
        .submit(
            event(),
            Answer::MultiSelect {
                keys: vec!["a".into(), "b".into()],
            },
            AttemptId::new("a1").expect("id"),
            UtcMillis(1),
        )
        .expect("graded");
    let again = s
        .submit(
            event(),
            Answer::MultiSelect {
                keys: vec!["b".into(), "a".into()],
            },
            AttemptId::new("a2").expect("id"),
            UtcMillis(2),
        )
        .expect("replayed");
    assert!(again.replayed && again.receipt.attempt_id == first.receipt.attempt_id);
    assert_eq!(s.attempts().len(), 1);
    // Sequences stay order-sensitive.
    let a = Answer::Sequence {
        keys: vec!["x".into(), "y".into()],
    };
    let b = Answer::Sequence {
        keys: vec!["y".into(), "x".into()],
    };
    assert_ne!(a.digest(), b.digest());
}

#[test]
fn session_started_carries_the_input_and_the_scene_table() {
    // Correctness 4 / UX 1: non-scene tasks were unrenderable from the wire response.
    use atlas_core::model::RequestId;
    use atlas_core::port::{Response, SessionStarted, decode_response, encode};
    let slope = Pack::parse(include_str!("../../../packs/retired/slope.r1.json")).expect("valid");
    let p = assert_valid(&kinds_pack());
    for (pack, task) in [
        (&p, "choice"),
        (&p, "seq"),
        (&p, "expr"),
        (&slope, "rise-over-run"),
    ] {
        let s = begin(pack, task, Mode::Guided);
        let started = SessionStarted::from_view(
            RequestId::new("q").expect("id"),
            &s.view(),
            s.task_view().scene,
        );
        assert_eq!(started.input.as_ref(), Some(&s.view().input));
        let text = encode(&Response::SessionStarted(started.clone()));
        assert!(
            !text.contains("\"correct\"") && !text.contains("\"order\"") && !text.contains("2*x+1"),
            "{text}"
        );
        assert_eq!(
            decode_response(&text).expect("decodes"),
            Response::SessionStarted(started)
        );
    }
    let s = begin(&slope, "rise-over-run", Mode::Guided);
    let started = SessionStarted::from_view(
        RequestId::new("q").expect("id"),
        &s.view(),
        s.task_view().scene,
    );
    let scene = started.task_scene.expect("table_only scene");
    assert_eq!(scene.table().map(|t| t.rows.len()), Some(2));
}

#[test]
fn attention_hint_is_skipped_without_a_scene_and_not_counted() {
    // UX 4: an empty focus hint counted as assistance. The level is skipped: nothing
    // is recorded for it, and the ladder starts at the principle.
    let p = assert_valid(&kinds_pack());
    let mut s = begin(&p, "num", Mode::Guided);
    assert_eq!(s.next_hint(), Some(HintLevel::Principle));
    assert_eq!(s.view().hints_used, 0);
    submit(&mut s, 1, Answer::Numeric { value: 3.25 });
    assert_eq!(s.evidence(), atlas_core::session::Evidence::FirstTry);
}

#[test]
fn assessment_scene_items_carry_start_and_table() {
    // UX 2: a scene item showed only its kind.
    let p = Pack::parse(include_str!("../../../packs/sine.json")).expect("valid");
    let items = items_from_pack(&p);
    let mut run = AssessmentRun::start(
        RunId::new("r").expect("id"),
        AssessmentKind::Exam,
        items.clone(),
        2,
        UtcMillis(0),
    )
    .expect("run");
    while let Some(view) = run.current() {
        let id = &run.order()[view.index];
        let task = p.task(id).expect("task");
        assert_eq!(
            view.scene,
            task.scene.as_ref().map(atlas_core::pack::Scene::view),
            "{id}"
        );
        if let Some(scene) = &view.scene {
            assert!(scene.table().is_some_and(|t| !t.rows.is_empty()));
        }
        assert!(
            !serde_json::to_string(&view)
                .expect("ser")
                .contains("misconceptions")
        );
        run.submit(task.answer.solution()).expect("graded");
    }
    // A scene goal that does not fit the item's scene is refused.
    let mut bad = items;
    let i = bad
        .iter()
        .position(|i| i.scene.as_ref().and_then(|s| s.start()).is_some())
        .expect("scene item");
    bad[i].scene = Some(atlas_core::pack::Scene::TableOnly {
        table: bad[i]
            .scene
            .as_ref()
            .and_then(|s| s.table())
            .cloned()
            .expect("table"),
    });
    assert!(
        AssessmentRun::start(
            RunId::new("r").expect("id"),
            AssessmentKind::Exam,
            bad.clone(),
            2,
            UtcMillis(0)
        )
        .is_ok(),
        "no start state to compare"
    );
    bad[i].scene = Some(atlas_core::pack::Scene::Model {
        start: SceneState::new(SceneKind::Ohm, &[0]).expect("valid"),
        table: None,
    });
    assert!(matches!(
        AssessmentRun::start(
            RunId::new("r").expect("id"),
            AssessmentKind::Exam,
            bad,
            2,
            UtcMillis(0)
        ),
        Err(atlas_core::assessment::AssessmentError::MalformedItem { .. })
    ));
}

#[test]
fn worked_solution_keys_are_all_in_the_input_spec() {
    // UX 5: the solution names option keys; the view maps them to texts via the InputSpec.
    for text in [
        include_str!("../../../packs/sine.json"),
        include_str!("../../../packs/binary-search.json"),
        include_str!("../../../packs/powers-of-two.json"),
    ] {
        let p = Pack::parse(text).expect("valid");
        for t in p.tasks() {
            let keys: Vec<String> = match t.answer.input(0) {
                InputSpec::Choice { options } | InputSpec::MultiSelect { options } => {
                    options.iter().map(|o| o.key.clone()).collect()
                }
                InputSpec::Sequence { items } => items.iter().map(|o| o.key.clone()).collect(),
                _ => continue,
            };
            let used: Vec<String> = match t.answer.solution() {
                Answer::Key { key } => vec![key],
                Answer::MultiSelect { keys } | Answer::Sequence { keys } => keys,
                other => panic!("{other:?}"),
            };
            assert!(used.iter().all(|k| keys.contains(k)), "{}", t.id);
        }
    }
}

#[test]
fn plot_expressions_never_reach_learner_views() {
    // Coordinator security flag: a function_plot carried its `expr` string into TaskView,
    // ItemView and SessionStarted; with an expression answer equal to the plot that is the key.
    use atlas_core::model::RequestId;
    use atlas_core::port::{Response, SessionStarted, encode};
    let plot = |expr: &str| {
        json!({"kind": "function_plot", "expr": expr, "x": [-2, 2], "y": [-4, 6],
               "table": table(json!([[0, 1], [1, 3]]))})
    };
    let mut leak =
        with_answer(json!({"kind": "expression", "expr": "2*x+1", "vars": {"x": [-3, 3]}}));
    leak["tasks"][0]["scene"] = plot("2*x+1");
    assert_issue(&leak, "scene_reveals_answer", "/tasks/0/scene/expr");
    // Equivalent forms and another variable name are caught too.
    leak["tasks"][0]["scene"] = plot("1+x+x");
    leak["tasks"][0]["answer"] =
        json!({"kind": "expression", "expr": "2t+1", "vars": {"t": [-3, 3]}});
    assert_issue(&leak, "scene_reveals_answer", "/tasks/0/scene/expr");
    // A plot of something else is fine, and its expression stays out of every view.
    let mut ok =
        with_answer(json!({"kind": "expression", "expr": "2*x+1", "vars": {"x": [-3, 3]}}));
    ok["tasks"][0]["scene"] = json!({"kind": "function_plot", "expr": "x^2+1", "x": [-2, 2], "y": [0, 6],
        "table": table(json!([[0, 1], [1, 2]]))});
    let p = assert_valid(&ok);
    let s = begin(&p, "a", Mode::Exam);
    let started = SessionStarted::from_view(
        RequestId::new("q").expect("id"),
        &s.view(),
        s.task_view().scene,
    );
    let mut run = AssessmentRun::start(
        RunId::new("r").expect("id"),
        AssessmentKind::Exam,
        items_from_pack(&p),
        0,
        UtcMillis(0),
    )
    .expect("run");
    let mut item_views = Vec::new();
    while let Some(v) = run.current() {
        item_views.push(serde_json::to_string(&v).expect("ser"));
        let id = run.order()[v.index].clone();
        run.submit(p.task(&id).expect("task").answer.solution())
            .expect("graded");
    }
    let texts = [
        serde_json::to_string(&s.task_view()).expect("ser"),
        serde_json::to_string(&s.view()).expect("ser"),
        encode(&Response::SessionStarted(started)),
    ];
    for text in texts.iter().chain(&item_views) {
        assert!(
            !text.contains("x^2+1") && !text.contains("\"expr\"") && !text.contains("2*x+1"),
            "{text}"
        );
    }
    // The view draws from sampled points over the x range instead.
    let view = s.task_view().scene.expect("scene");
    let j = serde_json::to_value(&view).expect("ser");
    assert_eq!(j["type"], json!("function_plot"));
    let points = j["points"].as_array().expect("points");
    assert!(points.len() >= 64);
    assert_eq!(points[0], json!([-2.0, 5.0]));
    assert_eq!(points[points.len() - 1], json!([2.0, 5.0]));
}
