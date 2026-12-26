//! "Model-written" invalid packs (packs/fixtures/invalid): each is refused with exactly the
//! issues listed in expected.json, in order, code and JSON Pointer. Coverage runs both
//! ways: every fixture is listed and every listed fixture exists.

use atlas_core::pack::{GENERATED_MAX_TASKS, GENERATED_MIN_TASKS, Pack, all_codes};
use serde_json::Value;
use std::collections::BTreeMap;

fn dir() -> String {
    format!(
        "{}/../../packs/fixtures/invalid",
        env!("CARGO_MANIFEST_DIR")
    )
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

#[test]
fn every_fixture_is_refused_with_exactly_its_expected_issues() {
    let expected_text =
        std::fs::read_to_string(format!("{}/expected.json", dir())).expect("expected.json");
    let expected: BTreeMap<String, Vec<BTreeMap<String, String>>> =
        serde_json::from_str(&expected_text).expect("expected.json shape");
    let mut files: Vec<String> = std::fs::read_dir(dir())
        .expect("fixture dir")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|f| f.ends_with(".json") && f != "expected.json")
        .collect();
    files.sort();
    assert!(files.len() >= 12, "{} fixtures", files.len());
    assert_eq!(
        files,
        expected.keys().cloned().collect::<Vec<_>>(),
        "fixtures and expected.json list the same files"
    );
    let codes = all_codes();
    for file in &files {
        let text = std::fs::read_to_string(format!("{}/{file}", dir())).expect("fixture");
        let report = Pack::check(&text);
        assert!(
            !report.valid && report.digest.is_none(),
            "{file} must be refused"
        );
        let got: Vec<(String, String)> = report
            .problems
            .iter()
            .map(|p| (p.code.to_owned(), p.path.clone()))
            .collect();
        let want: Vec<(String, String)> = expected[file]
            .iter()
            .map(|m| (m["code"].clone(), m["path"].clone()))
            .collect();
        assert!(!want.is_empty(), "{file}: no expected issue");
        assert_eq!(got, want, "{file}");
        // Same report on a second run, codes documented, paths point into the document.
        assert_eq!(Pack::check(&text), report, "{file}: deterministic");
        let doc: Option<Value> = serde_json::from_str(&text).ok();
        for p in &report.problems {
            assert!(
                codes.contains(&p.code),
                "{file}: undocumented code {}",
                p.code
            );
            assert!(!p.message.is_empty());
            if let Some(doc) = &doc {
                assert!(
                    resolves(doc, p.code, &p.path),
                    "{file}: {} does not resolve",
                    p.path
                );
            }
        }
    }
}

/// The fixtures of the generated profile (`Pack::check_generated`): a pack drafted by a
/// model has 3 to 8 tasks and no goal that rests on guessable answers alone. Each is a
/// valid pack under the ordinary rules and refused with exactly its expected issues under
/// the generated ones; the CLI and the ordinary fixtures above never see this folder.
#[test]
fn generated_profile_fixtures_are_refused_only_by_the_generated_checks() {
    let gdir = format!("{}/generated", dir());
    let expected: BTreeMap<String, Vec<BTreeMap<String, String>>> = serde_json::from_str(
        &std::fs::read_to_string(format!("{gdir}/expected.json")).expect("expected.json"),
    )
    .expect("expected.json shape");
    let mut files: Vec<String> = std::fs::read_dir(&gdir)
        .expect("generated fixture dir")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|f| f.ends_with(".json") && f != "expected.json")
        .collect();
    files.sort();
    assert_eq!(files, expected.keys().cloned().collect::<Vec<_>>());
    let codes = all_codes();
    for file in &files {
        let text = std::fs::read_to_string(format!("{gdir}/{file}")).expect("fixture");
        let ordinary = Pack::check(&text);
        assert!(ordinary.valid, "{file}: valid under the ordinary rules");
        let report = Pack::check_generated(&text);
        assert!(!report.valid && report.digest.is_none(), "{file}");
        let got: Vec<(String, String)> = report
            .problems
            .iter()
            .map(|p| (p.code.to_owned(), p.path.clone()))
            .collect();
        let want: Vec<(String, String)> = expected[file]
            .iter()
            .map(|m| (m["code"].clone(), m["path"].clone()))
            .collect();
        assert_eq!(got, want, "{file}");
        let doc: Value = serde_json::from_str(&text).unwrap();
        for p in &report.problems {
            assert!(codes.contains(&p.code), "{file}: undocumented {}", p.code);
            assert!(resolves(&doc, p.code, &p.path), "{file}: {}", p.path);
        }
    }
    assert_eq!((GENERATED_MIN_TASKS, GENERATED_MAX_TASKS), (3, 8));
}

/// The two new rules are generated-profile only: they never touch the ordinary check
/// (stored and imported packs stay readable) and the bounds are inclusive.
#[test]
fn the_generated_profile_counts_tasks_and_judges_guessable_goals() {
    let gdir = format!("{}/generated", dir());
    let read = |f: &str| std::fs::read_to_string(format!("{gdir}/{f}")).expect("fixture");
    // The shipped packs satisfy the generated rules too (so the rules are not stricter
    // than what the project itself calls a lesson).
    let packs = format!("{}/../../packs", env!("CARGO_MANIFEST_DIR"));
    let mut shipped = 0;
    for e in std::fs::read_dir(&packs).expect("packs dir") {
        let path = e.unwrap().path();
        if path.extension().is_some_and(|x| x == "json") {
            let text = std::fs::read_to_string(&path).unwrap();
            let r = Pack::check_generated(&text);
            assert!(r.valid, "{}: {:?}", path.display(), r.problems);
            shipped += 1;
        }
    }
    assert_eq!(shipped, 7);
    // 2 tasks: refused. 3 and 8: accepted. 9: refused.
    let few = read("too-few-tasks.json");
    let mut v: Value = serde_json::from_str(&few).unwrap();
    let extra: Vec<Value> = (0..7)
        .map(|k| {
            let mut t = v["tasks"][1].clone();
            t["id"] = format!("more-{k}").into();
            t["requires"] = Value::Array(vec!["count-glucose".into()]);
            t
        })
        .collect();
    let mut goals: Vec<Value> = v["goals"].as_array().unwrap().clone();
    for (i, t) in extra.iter().enumerate() {
        v["tasks"].as_array_mut().unwrap().push(t.clone());
        goals.push(t["id"].clone());
        let n = v["tasks"].as_array().unwrap().len();
        v["goals"] = Value::Array(goals.clone());
        let text = v.to_string();
        let ok = (GENERATED_MIN_TASKS..=GENERATED_MAX_TASKS).contains(&n);
        let report = Pack::check_generated(&text);
        assert_eq!(
            report.valid, ok,
            "{n} tasks (step {i}): {:?}",
            report.problems
        );
        assert!(Pack::check(&text).valid, "{n} tasks are fine ordinarily");
    }
    // A goal with a non-guessable prerequisite is fine; a boolean goal alone is not.
    let g = read("goal-only-guessable.json");
    let mut v: Value = serde_json::from_str(&g).unwrap();
    assert!(!Pack::check_generated(&g).valid);
    v["tasks"][2]["requires"] = serde_json::json!(["which-gas", "count-glucose"]);
    assert!(Pack::check_generated(&v.to_string()).valid);
    // The guessable kinds: true or false, single choice, 2-option multi-select and
    // 2-item sequence; a 3-option multi-select and a 3-item sequence are not guessable.
    // The probe is a goal alone (two integer fillers keep the task count legal).
    let probe = |answer: Value| {
        let filler = |id: &str| {
            serde_json::json!({
                "id": id, "title": "Filler", "prompt": "Six plus one?", "hint": "Add.",
                "answer": {"kind": "integer", "value": 7}
            })
        };
        let mut task = filler("probe");
        task["answer"] = answer;
        let mut v: Value = serde_json::from_str(&g).unwrap();
        v["tasks"] = Value::Array(vec![task, filler("filler-1"), filler("filler-2")]);
        v["goals"] = serde_json::json!(["probe", "filler-1", "filler-2"]);
        v["sources"] = Value::Array(Vec::new());
        let report = Pack::check_generated(&v.to_string());
        let bad: Vec<_> = report
            .problems
            .iter()
            .map(|p| (p.code, p.path.as_str()))
            .collect();
        assert!(
            bad.is_empty() || bad == [("goal_only_guessable", "/goals/0")],
            "{bad:?}"
        );
        !report.valid
    };
    let opt = |k: &str| serde_json::json!({"key": k, "text": k.to_uppercase()});
    assert!(probe(serde_json::json!({"kind": "boolean", "value": true})));
    assert!(probe(
        serde_json::json!({"kind": "choice", "options": [opt("a"), opt("b")], "correct": "a"})
    ));
    assert!(probe(serde_json::json!({
        "kind": "multi_select", "options": [opt("a"), opt("b")], "correct": ["a"]
    })));
    assert!(probe(serde_json::json!({
        "kind": "sequence", "items": [opt("a"), opt("b")], "order": ["b", "a"]
    })));
    assert!(!probe(serde_json::json!({
        "kind": "multi_select", "options": [opt("a"), opt("b"), opt("c")], "correct": ["a"]
    })));
    assert!(!probe(serde_json::json!({
        "kind": "sequence", "items": [opt("a"), opt("b"), opt("c")], "order": ["c", "a", "b"]
    })));
    assert!(!probe(serde_json::json!({"kind": "integer", "value": 4})));
}

/// The micro-practice profile changes the task count only.
#[test]
fn a_practice_pack_has_one_to_three_tasks_and_no_guessable_goal() {
    let task = |id: &str, answer: Value| {
        serde_json::json!({
            "id": id, "title": "Sum", "prompt": "Six plus one?", "hint": "Count on.",
            "answer": answer
        })
    };
    let pack = |tasks: Vec<Value>, goals: &[&str]| {
        serde_json::json!({
            "schema": 2, "id": "gen.p", "rev": 1, "locale": "en", "title": "Sums",
            "goals": goals, "tasks": tasks
        })
        .to_string()
    };
    let codes = |text: &str| -> Vec<&'static str> {
        let report = Pack::check_practice(text);
        report.problems.iter().map(|p| p.code).collect()
    };
    let int = || serde_json::json!({"kind": "integer", "value": 7});
    let ids = ["a", "b", "c", "d"];
    for n in 1..=4 {
        let text = pack(ids[..n].iter().map(|i| task(i, int())).collect(), &ids[..n]);
        let expected: &[&str] = if n <= 3 {
            &[]
        } else {
            &["generated_task_count"]
        };
        assert_eq!(codes(&text), expected, "{n} tasks");
        // The profile of a drafted lesson did not move.
        assert_eq!(Pack::check_generated(&text).valid, n >= 3, "{n} tasks");
    }
    let yes = || serde_json::json!({"kind": "boolean", "value": true});
    let alone = pack(vec![task("a", yes())], &["a"]);
    assert_eq!(codes(&alone), ["goal_only_guessable"]);
    // A guessable question on the way to a goal that is not is fine.
    let mut goal = task("b", int());
    goal["requires"] = serde_json::json!(["a"]);
    assert_eq!(codes(&pack(vec![task("a", yes()), goal], &["b"])), [""; 0]);
    assert_eq!(codes(&pack(Vec::new(), &["a"])).first(), Some(&"no_tasks"));
}
