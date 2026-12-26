//! Shared by the generation suites: the requests of the docs example and of the invalid
//! fixtures, and the scripted repair of every fixture (what a model sends back after the
//! repair message). Included with `#[path]` so the pure suite needs no adapters.
#![allow(dead_code)]

use atlas_tutor::generate::{DraftRequest, DraftSource, Level, SourceLocation, prompt};
use serde_json::{Value, json};

pub const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packs/fixtures/invalid");

/// The request whose source matches the full example of docs/packs.md.
pub fn ohm_request() -> DraftRequest {
    DraftRequest {
        pack_id: "example.ohm".into(),
        locale: "en".into(),
        topic: "Ohm's law".into(),
        goal: "Compute currents and write the law for a 4 ohm resistor.".into(),
        level: Level::Beginner,
        source: Some(DraftSource {
            title: "Physics notes, chapter 3".into(),
            text: "The current through a resistor is the voltage divided by the resistance: I = U / R."
                .into(),
            location: SourceLocation::Pages([41, 42]),
        }),
    }
}

/// The request the invalid fixtures were "drafted" for.
pub fn photosynthesis_request() -> DraftRequest {
    DraftRequest {
        pack_id: "draft.photosynthesis".into(),
        locale: "en".into(),
        topic: "Photosynthesis".into(),
        goal: String::new(),
        level: Level::Beginner,
        source: Some(DraftSource {
            title: "Biology textbook, chapter 8".into(),
            text: "6 CO2 + 6 H2O -> C6H12O6 + 6 O2".into(),
            location: SourceLocation::Pages([112, 113]),
        }),
    }
}

/// `text` as a model of the current prompt writes it: every number carries its
/// calculation. The fixtures are shared with the core suite, and no pack has that field.
/// A text that is no JSON stays as it is.
pub fn with_calc(text: &str) -> String {
    let Ok(mut v) = serde_json::from_str::<Value>(text) else {
        return text.to_string();
    };
    let mut changed = false;
    for task in v["tasks"].as_array_mut().into_iter().flatten() {
        let Some(answer) = task.get_mut("answer") else {
            continue;
        };
        if matches!(answer["kind"].as_str(), Some("numeric" | "integer")) {
            let calc = answer["value"]
                .as_f64()
                .map_or("1".into(), |n| n.to_string());
            answer["calc"] = json!(calc);
            changed = true;
        }
    }
    if changed {
        serde_json::to_string_pretty(&v).unwrap()
    } else {
        text.to_string()
    }
}

/// A fixture as a reply.
pub fn fixture_reply(name: &str) -> String {
    with_calc(&std::fs::read_to_string(format!("{FIXTURES}/{name}")).unwrap())
}

pub fn example() -> String {
    prompt::full_example().to_string()
}

/// One step of a scripted repair: set a JSON Pointer (inserting into an object when the
/// last key is new) or remove it.
pub enum Fix {
    Set(&'static str, Value),
    Remove(&'static str),
    /// Appends to the array at the pointer.
    Push(&'static str, Value),
}

/// The independent third task the fixtures carry (see packs/fixtures/invalid).
pub fn oxygen_task() -> Value {
    json!({
        "id": "oxygen-count",
        "title": "Molecules of O2",
        "prompt": "How many O2 molecules are released when one glucose molecule is made?",
        "hint": "The equation shows as many O2 as CO2.",
        "answer": {"kind": "integer", "value": 6},
        "misconceptions": [{
            "tag": "one-oxygen",
            "repair": "Six O2 molecules are released, one for each CO2 used.",
            "answers": [1]
        }]
    })
}

pub fn apply(text: &str, fixes: &[Fix]) -> String {
    let mut v: Value = serde_json::from_str(text).unwrap();
    for fix in fixes {
        match fix {
            Fix::Set(ptr, value) => {
                if let Some(slot) = v.pointer_mut(ptr) {
                    *slot = value.clone();
                } else {
                    let (parent, key) = ptr.rsplit_once('/').unwrap();
                    v.pointer_mut(parent)
                        .and_then(Value::as_object_mut)
                        .unwrap_or_else(|| panic!("no parent for {ptr}"))
                        .insert(key.to_string(), value.clone());
                }
            }
            Fix::Push(ptr, value) => {
                v.pointer_mut(ptr)
                    .and_then(Value::as_array_mut)
                    .unwrap_or_else(|| panic!("no array at {ptr}"))
                    .push(value.clone());
            }
            Fix::Remove(ptr) => {
                let (parent, key) = ptr.rsplit_once('/').unwrap();
                match v.pointer_mut(parent).unwrap() {
                    Value::Object(m) => {
                        m.remove(key).unwrap_or_else(|| panic!("nothing at {ptr}"));
                    }
                    Value::Array(a) => {
                        a.remove(key.parse::<usize>().unwrap());
                    }
                    _ => panic!("cannot remove {ptr}"),
                }
            }
        }
    }
    serde_json::to_string_pretty(&v).unwrap()
}

/// The scripted repair of each invalid fixture: what a model would send back after the
/// repair message. Returns the repaired text.
pub fn scripted_repair(name: &str, text: &str) -> String {
    use Fix::*;
    let fixes: Vec<Fix> = match name {
        "bad-choice.json" => vec![
            Set("/tasks/0/answer/options/1/key", json!("b")),
            Set("/tasks/0/answer/correct", json!("a")),
        ],
        "cycle.json" => vec![Remove("/tasks/0/requires")],
        "forbidden-expression.json" | "unknown-function.json" => {
            vec![Set("/tasks/1/answer/expr", json!("6n"))]
        }
        "free-text-answer.json" | "missing-contract.json" => {
            vec![Set(
                "/tasks/1/answer",
                json!({"kind": "integer", "value": 6}),
            )]
        }
        "misconception-correct.json" => {
            vec![Set("/tasks/1/misconceptions/0/answers", json!([1]))]
        }
        "missing-table.json" => vec![Set(
            "/tasks/0/scene/table",
            json!({"caption": "CO2 for n glucose", "columns": ["n", "CO2"], "rows": [[1, 6], [2, 12]]}),
        )],
        "orphan-task.json" => vec![Remove("/tasks/2")],
        "param-out-of-range.json" => vec![Set("/tasks/0/scene/params", json!([45]))],
        "plot-reveals-answer.json" => vec![
            Set("/tasks/1/scene/expr", json!("x")),
            Set("/tasks/1/scene/table/rows", json!([[1, 1], [2, 2]])),
        ],
        "schema-as-string.json" => vec![Set("/schema", json!(2))],
        "sequence-not-permutation.json" => vec![Set(
            "/tasks/0/answer/order",
            json!(["absorb", "split", "fix"]),
        )],
        "several-defects.json" => vec![
            Set("/rev", json!(1)),
            Set("/locale", json!("en")),
            Set("/tasks/1/answer/abs_tol", json!(0)),
            Set("/tasks/1/answer/unit", json!("molecules")),
            Set("/goals", json!(["count-glucose", "oxygen-count"])),
        ],
        // Generated profile (packs/fixtures/invalid/generated): task count and goals.
        "generated/too-few-tasks.json" => vec![
            Push("/tasks", oxygen_task()),
            Push("/goals", json!("oxygen-count")),
        ],
        "generated/too-many-tasks.json" => {
            vec![Set("/goals", json!(["step-8"])), Remove("/tasks/8")]
        }
        "generated/goal-only-guessable.json" => vec![Set(
            "/tasks/2/requires",
            json!(["which-gas", "count-glucose"]),
        )],
        "table-mismatch.json" => vec![Set("/tasks/0/scene/table/rows/1/1", json!(0.866))],
        "unknown-excerpt.json" => vec![
            Set("/tasks/0/sources/0/excerpt", json!("eq")),
            Set("/tasks/0/sources/1/location", json!({"pages": [112, 112]})),
        ],
        "unknown-fields.json" => vec![
            Remove("/difficulty"),
            Remove("/tasks/0/explanation_html"),
            Remove("/tasks/1/answer/tolerance"),
        ],
        "unknown-scene.json" => vec![
            Set("/tasks/0/scene/kind", json!("table_only")),
            Remove("/tasks/0/scene/html"),
        ],
        "unreachable-goal.json" => vec![Remove("/tasks/1/requires/1")],
        // Not JSON or too deep: the model sends a whole new pack.
        "trailing-comma.json" => return with_calc(&trim_trailing_commas(text)),
        "too-deep.json" => {
            let base = std::fs::read_to_string(format!("{FIXTURES}/cycle.json")).unwrap();
            return with_calc(&apply(&base, &[Remove("/tasks/0/requires")]));
        }
        other => panic!("no scripted repair for {other}"),
    };
    with_calc(&apply(text, &fixes))
}

/// Removes every comma that is followed (after whitespace) by `]` or `}`.
pub fn trim_trailing_commas(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if c == ',' {
            let next = chars[i + 1..].iter().find(|c| !c.is_whitespace());
            if matches!(next, Some(']') | Some('}')) {
                continue;
            }
        }
        out.push(c);
    }
    out
}

/// Expected problems of each fixture: the core's codes from expected.json plus the
/// drafter's own (only the `html` scene field holds markup).
pub fn expected_problems(name: &str) -> Vec<(String, String)> {
    // `generated/<file>` has its own expectation file: its codes belong to the generated
    // profile only (`Pack::check_generated`).
    let (dir, file) = match name.split_once('/') {
        Some((dir, file)) => (format!("{FIXTURES}/{dir}"), file),
        None => (FIXTURES.to_string(), name),
    };
    let expected: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{dir}/expected.json")).unwrap())
            .unwrap();
    let mut out: Vec<(String, String)> = expected[file]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["code"].as_str().unwrap().to_string(),
                p["path"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    match name {
        "unknown-scene.json" => out.push(("prose_markup".into(), "/tasks/0/scene/html".into())),
        "unknown-fields.json" => {
            out.push(("prose_markup".into(), "/tasks/0/explanation_html".into()))
        }
        _ => {}
    }
    out
}

pub fn fixture_names() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(FIXTURES)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .filter(|n| n.ends_with(".json") && n != "expected.json")
        .collect();
    names.sort();
    // The fixtures of the generated profile: refused only by `Pack::check_generated`.
    let mut generated: Vec<String> = std::fs::read_dir(format!("{FIXTURES}/generated"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .filter(|n| n.ends_with(".json") && n != "expected.json")
        .map(|n| format!("generated/{n}"))
        .collect();
    generated.sort();
    names.extend(generated);
    names
}

pub fn with(text: &str, ptr: &'static str, value: Value) -> String {
    apply(text, &[Fix::Set(ptr, value)])
}
