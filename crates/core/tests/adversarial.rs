//! Untrusted pack input (stage 01b, for model-drafted packs in 05b): arbitrary JSON, random
//! text, truncated and mutated built-in packs never panic, and every issue path points into
//! the document. Each planted defect, put into every one of the seven built-in packs,
//! yields its specific code.

use atlas_core::expr::Expr;
use atlas_core::limits::{MAX_PACK_BYTES, MAX_PACK_DEPTH, MAX_TASKS};
use atlas_core::pack::{Pack, all_codes};
use proptest::prelude::*;
use serde_json::{Map, Value, json};

const BUILTIN: [&str; 7] = [
    include_str!("../../../packs/sine.json"),
    include_str!("../../../packs/parabola.json"),
    include_str!("../../../packs/slope.json"),
    include_str!("../../../packs/harmonic.json"),
    include_str!("../../../packs/ohm.json"),
    include_str!("../../../packs/binary-search.json"),
    include_str!("../../../packs/powers-of-two.json"),
];

fn builtin() -> Vec<Value> {
    BUILTIN
        .iter()
        .map(|t| serde_json::from_str(t).expect("json"))
        .collect()
}

fn codes(v: &Value) -> Vec<&'static str> {
    Pack::check(&v.to_string())
        .problems
        .iter()
        .map(|p| p.code)
        .collect()
}

/// The pointer resolves in the document. Only a missing member (its code says so) may
/// point at where it belongs, so then its parent must resolve (review 01b).
fn resolves(doc: &Value, code: &str, path: &str) -> bool {
    if path.is_empty() || doc.pointer(path).is_some() {
        return true;
    }
    matches!(code, "missing_field" | "answer_missing" | "table_missing")
        && doc.pointer(&path[..path.rfind('/').unwrap_or(0)]).is_some()
}

/// Checks the invariants every report must meet, whatever the input.
fn check_report(text: &str) {
    let report = Pack::check(text);
    let doc: Option<Value> = serde_json::from_str(text).ok();
    let known = all_codes();
    if report.valid {
        assert!(report.problems.is_empty() && report.digest.is_some());
        let pack = Pack::parse(text).expect("valid");
        let canonical = pack.canonical_json();
        assert_eq!(
            Pack::parse(&canonical).expect("canonical").digest(),
            pack.digest()
        );
    } else {
        assert!(!report.problems.is_empty() && report.digest.is_none());
    }
    assert!(report.problems.len() <= 501);
    for p in &report.problems {
        assert!(known.contains(&p.code), "undocumented {}", p.code);
        if let Some(doc) = &doc {
            assert!(
                resolves(doc, p.code, &p.path),
                "{} does not resolve",
                p.path
            );
        }
    }
}

// ------------------------------------------------------------------ strategies

const KEYS: &[&str] = &[
    "schema",
    "id",
    "rev",
    "locale",
    "title",
    "goals",
    "sources",
    "tasks",
    "requires",
    "prompt",
    "hint",
    "scene",
    "answer",
    "misconceptions",
    "kind",
    "params",
    "table",
    "caption",
    "columns",
    "rows",
    "expr",
    "x",
    "y",
    "value",
    "abs_tol",
    "rel_tol",
    "unit",
    "options",
    "correct",
    "key",
    "text",
    "items",
    "order",
    "vars",
    "samples",
    "goal",
    "tag",
    "repair",
    "answers",
    "excerpt",
    "excerpts",
    "location",
    "pages",
    "lines",
    "section",
];

const WORDS: &[&str] = &[
    "numeric",
    "integer",
    "boolean",
    "choice",
    "multi_select",
    "sequence",
    "expression",
    "scene",
    "unit_circle",
    "vertex_form",
    "line",
    "harmonic",
    "ohm",
    "halving",
    "powers_of_two",
    "function_plot",
    "table_only",
    "html",
    "en",
    "a",
    "b",
    "x",
    "sin(x)",
    "x;1",
    "2^x",
];

fn arb_leaf() -> impl Strategy<Value = Value> {
    prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::from),
        any::<i64>().prop_map(Value::from),
        (-3i64..400).prop_map(Value::from),
        any::<f64>().prop_map(|f| json!(f)),
        prop::sample::select(WORDS).prop_map(Value::from),
        "[ -~]{0,16}".prop_map(Value::from),
        ".{0,8}".prop_map(Value::from),
    ]
}

fn arb_json() -> impl Strategy<Value = Value> {
    arb_leaf().prop_recursive(8, 128, 8, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..8).prop_map(Value::Array),
            prop::collection::vec(
                (
                    prop_oneof![
                        prop::sample::select(KEYS).prop_map(String::from),
                        "[a-z/~]{1,6}"
                    ],
                    inner
                ),
                0..8
            )
            .prop_map(|kv| Value::Object(kv.into_iter().collect::<Map<_, _>>())),
        ]
    })
}

/// Every JSON Pointer in a document, the root included.
fn pointers(v: &Value, here: String, out: &mut Vec<String>) {
    out.push(here.clone());
    match v {
        Value::Array(a) => {
            for (i, x) in a.iter().enumerate() {
                pointers(x, format!("{here}/{i}"), out);
            }
        }
        Value::Object(m) => {
            for (k, x) in m {
                let k = k.replace('~', "~0").replace('/', "~1");
                pointers(x, format!("{here}/{k}"), out);
            }
        }
        _ => {}
    }
}

#[derive(Debug, Clone)]
enum Mutation {
    Replace(Value),
    Remove,
    Duplicate,
    InsertKey(String, Value),
}

fn arb_mutation() -> impl Strategy<Value = Mutation> {
    prop_oneof![
        3 => arb_leaf().prop_map(Mutation::Replace),
        1 => arb_json().prop_map(Mutation::Replace),
        2 => Just(Mutation::Remove),
        1 => Just(Mutation::Duplicate),
        1 => (prop::sample::select(KEYS).prop_map(String::from), arb_leaf())
            .prop_map(|(k, v)| Mutation::InsertKey(k, v)),
    ]
}

fn mutate(doc: &mut Value, selector: usize, m: &Mutation) {
    let mut all = Vec::new();
    pointers(doc, String::new(), &mut all);
    let path = &all[selector % all.len()];
    match m {
        Mutation::Replace(v) => {
            if let Some(slot) = doc.pointer_mut(path) {
                *slot = v.clone();
            }
        }
        Mutation::Remove | Mutation::Duplicate => {
            let Some(cut) = path.rfind('/') else { return };
            let (parent, last) = (&path[..cut], &path[cut + 1..]);
            let last = last.replace("~1", "/").replace("~0", "~");
            match doc.pointer_mut(parent) {
                Some(Value::Object(o)) if matches!(m, Mutation::Remove) => {
                    o.remove(&last);
                }
                Some(Value::Array(a)) => {
                    if let Ok(i) = last.parse::<usize>() {
                        if matches!(m, Mutation::Remove) {
                            a.remove(i);
                        } else {
                            let x = a[i].clone();
                            a.insert(i, x);
                        }
                    }
                }
                _ => {}
            }
        }
        Mutation::InsertKey(k, v) => {
            if let Some(Value::Object(o)) = doc.pointer_mut(path) {
                o.insert(k.clone(), v.clone());
            }
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 512, ..ProptestConfig::default() })]

    #[test]
    fn arbitrary_json_never_panics(v in arb_json(), schema in prop_oneof![Just(json!(1)), Just(json!(2)), arb_leaf()]) {
        check_report(&v.to_string());
        // The same value as a pack body, so the deeper checks run too.
        let mut doc = v;
        if let Value::Object(o) = &mut doc {
            o.insert("schema".into(), schema);
        }
        check_report(&doc.to_string());
    }

    #[test]
    fn arbitrary_text_never_panics(text in "(?s).{0,400}") {
        check_report(&text);
    }

    #[test]
    fn mutated_builtin_packs_never_panic(
        pack in 0usize..7,
        steps in prop::collection::vec((any::<usize>(), arb_mutation()), 1..6),
    ) {
        let mut doc = builtin().swap_remove(pack);
        for (selector, m) in &steps {
            mutate(&mut doc, *selector, m);
        }
        check_report(&doc.to_string());
    }

    #[test]
    fn truncated_builtin_packs_never_panic(pack in 0usize..7, cut in any::<prop::sample::Index>()) {
        // A proper prefix of the JSON object (trailing whitespace excluded) is never valid.
        let text = BUILTIN[pack].trim_end();
        let mut end = cut.index(text.len());
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        let report = Pack::check(&text[..end]);
        prop_assert!(!report.valid);
        prop_assert_eq!(report.problems[0].code, "json_syntax");
    }

    #[test]
    fn expressions_never_panic(
        text in "[-+*/^()0-9.xyepisncotaqrlbm ;,'\"=<>\\[\\]{}a-z]{0,60}",
        point in prop::collection::vec(-1e6f64..1e6, 2),
    ) {
        match Expr::parse(&text, &["x", "y"]) {
            Ok(e) => {
                let _ = e.eval(&point);
            }
            Err(e) => prop_assert!(all_codes().contains(&e.code())),
        }
    }
}

// ------------------------------------------------------------------ planted defects

fn tasks(doc: &mut Value) -> &mut Vec<Value> {
    doc["tasks"].as_array_mut().expect("tasks")
}

fn index_of(doc: &Value, pred: impl Fn(&Value) -> bool) -> usize {
    doc["tasks"]
        .as_array()
        .expect("tasks")
        .iter()
        .position(pred)
        .expect("a matching task in every built-in pack")
}

/// The index of a task with an expression answer; packs without one get an extra task, so
/// the defect is planted in all seven.
fn expression_task(doc: &mut Value) -> usize {
    if let Some(i) = doc["tasks"]
        .as_array()
        .expect("tasks")
        .iter()
        .position(|t| t["answer"]["kind"] == "expression")
    {
        return i;
    }
    tasks(doc).push(
        json!({"id": "extra-expr", "title": "E", "prompt": "P", "hint": "H",
        "answer": {"kind": "expression", "expr": "2*x", "vars": {"x": [0, 1]}}}),
    );
    tasks(doc).len() - 1
}

/// Plants a defect in each built-in pack and checks that the code is reported.
#[track_caller]
fn planted(code: &str, plant: impl Fn(&mut Value)) {
    for (n, mut doc) in builtin().into_iter().enumerate() {
        assert!(Pack::check(&doc.to_string()).valid);
        plant(&mut doc);
        let found = codes(&doc);
        assert!(
            found.contains(&code),
            "pack {n}: expected {code}, got {found:?}"
        );
    }
}

#[test]
fn planted_cycle() {
    planted("prerequisite_cycle", |doc| {
        // A task that has a prerequisite; make that prerequisite require it back.
        let i = index_of(doc, |t| {
            t["requires"].as_array().is_some_and(|r| !r.is_empty())
        });
        let me = doc["tasks"][i]["id"].clone();
        let first = doc["tasks"][i]["requires"][0].clone();
        let j = index_of(doc, |t| t["id"] == first);
        let req = doc["tasks"][j]
            .as_object_mut()
            .expect("task")
            .entry("requires")
            .or_insert_with(|| json!([]));
        req.as_array_mut().expect("requires").push(me);
    });
}

#[test]
fn planted_unreachable_goal() {
    planted("goal_unreachable", |doc| {
        let goal = doc["goals"][0].clone();
        let i = index_of(doc, |t| t["id"] == goal);
        doc["tasks"][i]["requires"] = json!(["a-task-the-model-forgot"]);
    });
    // Also when the missing link is a cycle rather than an unknown id.
    planted("goal_unreachable", |doc| {
        let goal = doc["goals"][0].clone();
        let i = index_of(doc, |t| t["id"] == goal);
        let n = tasks(doc).len();
        tasks(doc).push(
            json!({"id": "loop-a", "requires": ["loop-b"], "title": "A", "prompt": "P", "hint": "H",
            "answer": {"kind": "boolean", "value": true}}),
        );
        tasks(doc).push(
            json!({"id": "loop-b", "requires": ["loop-a"], "title": "B", "prompt": "P", "hint": "H",
            "answer": {"kind": "boolean", "value": true}}),
        );
        doc["tasks"][i]["requires"] = json!(["loop-a"]);
        assert_eq!(tasks(doc).len(), n + 2);
    });
}

#[test]
fn planted_missing_contract() {
    planted("answer_missing", |doc| {
        tasks(doc)[0]
            .as_object_mut()
            .expect("task")
            .remove("answer");
    });
    planted("unknown_answer_kind", |doc| {
        tasks(doc)[0]["answer"] = json!({"kind": "explanation", "text": "Discuss with a partner."});
    });
}

#[test]
fn planted_out_of_range_param() {
    planted("param_out_of_range", |doc| {
        let i = index_of(doc, |t| t["scene"]["params"].is_array());
        doc["tasks"][i]["scene"]["params"][0] = json!(10_000);
    });
    planted("number_out_of_range", |doc| {
        let i = expression_task(doc);
        let var = doc["tasks"][i]["answer"]["vars"]
            .as_object()
            .and_then(|m| m.keys().next().cloned())
            .expect("var");
        doc["tasks"][i]["answer"]["vars"][var] = json!([0, 1e9]);
    });
}

#[test]
fn planted_unknown_scene_kind() {
    planted("unknown_scene", |doc| {
        let i = index_of(doc, |t| t["scene"].is_object());
        doc["tasks"][i]["scene"]["kind"] = json!("iframe");
    });
    planted("table_missing", |doc| {
        let i = index_of(doc, |t| t["scene"].is_object());
        doc["tasks"][i]["scene"]
            .as_object_mut()
            .expect("scene")
            .remove("table");
    });
}

#[test]
fn planted_forbidden_expression_token() {
    for bad in [
        "; alert(1)",
        "' + document.cookie",
        "[0]",
        " = 1",
        "`x`",
        "{}",
    ] {
        planted("expr_forbidden_token", |doc| {
            let i = expression_task(doc);
            let expr = doc["tasks"][i]["answer"]["expr"]
                .as_str()
                .expect("expr")
                .to_owned();
            doc["tasks"][i]["answer"]["expr"] = json!(format!("{expr}{bad}"));
        });
    }
    planted("expr_unknown_name", |doc| {
        let i = expression_task(doc);
        doc["tasks"][i]["answer"]["expr"] = json!("constructor(1)");
    });
}

#[test]
fn planted_oversized_input() {
    // Text over the byte limit is refused before parsing.
    planted("too_large", |doc| {
        tasks(doc)[0]["prompt"] = json!("x".repeat(MAX_PACK_BYTES));
    });
    // Nesting over the depth limit is refused before parsing.
    planted("too_deep", |doc| {
        let mut nested = json!(1);
        for _ in 0..=MAX_PACK_DEPTH {
            nested = json!([nested]);
        }
        tasks(doc)[0]["answer"]["value"] = nested;
    });
    planted("too_many_tasks", |doc| {
        let template = tasks(doc)[0].clone();
        for i in 0..=MAX_TASKS {
            let mut t = template.clone();
            t["id"] = json!(format!("copy-{i}"));
            tasks(doc).push(t);
        }
    });
    planted("text_too_long", |doc| {
        tasks(doc)[0]["prompt"] = json!("p".repeat(2001));
    });
    planted("too_many_items", |doc| {
        tasks(doc)[0]["misconceptions"] = json!(
            (0..9)
                .map(|i| json!({"tag": format!("t{i}"), "repair": "R."}))
                .collect::<Vec<_>>()
        );
    });
    // A refused oversized pack reports one problem, quickly, at the root.
    let mut doc = builtin().swap_remove(0);
    tasks(&mut doc)[0]["prompt"] = json!("x".repeat(4 * MAX_PACK_BYTES));
    let report = Pack::check(&doc.to_string());
    assert_eq!(report.problems.len(), 1);
    assert_eq!(
        (report.problems[0].code, report.problems[0].path.as_str()),
        ("too_large", "")
    );
}
