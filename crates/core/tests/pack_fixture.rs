//! The reference pack fixture (`reference/contracts/parabola.json`) and typed rejections
//! of its mutations: dependency order, duplicates, unknown versions and numeric bounds.

use atlas_core::limits::{LimitError, MAX_TASKS};
use atlas_core::model::{Revision, TaskId};
use atlas_core::pack::{IssueKind, Pack, PackError, PackIssue};
use atlas_core::scene::{SceneError, SceneKind};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const FIXTURE: &str = include_str!("../../../reference/contracts/parabola.json");

fn fixture() -> Value {
    serde_json::from_str(FIXTURE).expect("fixture is JSON")
}

fn tid(s: &str) -> TaskId {
    TaskId::new(s).expect("valid id")
}

fn issues_of(v: &Value) -> Vec<PackIssue> {
    match Pack::parse(&v.to_string()) {
        Err(PackError::Invalid { issues }) => issues,
        other => panic!("expected Invalid, got {other:?}"),
    }
}

fn has(
    issues: &[PackIssue],
    task: Option<usize>,
    field: &str,
    pred: impl Fn(&IssueKind) -> bool,
) -> bool {
    issues
        .iter()
        .any(|i| i.task == task && i.field == field && pred(&i.kind))
}

#[test]
fn parses_the_reference_pack() {
    let p = Pack::parse(FIXTURE).expect("reference pack is valid");
    assert_eq!(p.id().as_str(), "atlas.quadratic");
    assert_eq!(p.rev(), Revision(1));
    assert_eq!(p.scene(), Some(SceneKind::VertexForm));
    assert_eq!(p.locale(), "en");
    assert_eq!(p.title(), "Moving a parabola");
    let ids: Vec<&str> = p.tasks().iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, ["shift", "steep", "flip", "wide"]);
    let goals: Vec<&[i32]> = p
        .tasks()
        .iter()
        .map(|t| t.goal().expect("goal").values())
        .collect();
    assert_eq!(
        goals,
        [&[2, 2, -1][..], &[4, 2, -1], &[-2, -2, 2], &[1, 0, -2]]
    );
    // The same invariants reference/contracts/check.py asserts, through the typed model.
    let mut seen = BTreeSet::new();
    for t in p.tasks() {
        assert!(
            t.requires.iter().all(|r| seen.contains(r)),
            "dependency order"
        );
        assert!(seen.insert(t.id.clone()), "unique ids");
        let g = t.goal().expect("goal").values();
        let [a, h, k] = [g[0], g[1], g[2]];
        assert!(0 < a.abs() && a.abs() <= 6 && h.abs().max(k.abs()) <= 3);
        assert_ne!(t.start(), t.goal());
    }
    assert_eq!(
        p.task(&tid("steep")).expect("exists").requires,
        vec![tid("shift")]
    );
}

#[test]
fn digest_is_independent_of_formatting() {
    let p = Pack::parse(FIXTURE).expect("valid");
    let pretty = serde_json::to_string_pretty(&fixture()).expect("ser");
    let q = Pack::parse(&pretty).expect("valid");
    assert_eq!(p.digest(), q.digest());
    let canonical = Pack::parse(&p.canonical_json()).expect("canonical parses");
    assert_eq!(canonical, p);
    // The canonical form matches the source vectors exactly (integers, not floats).
    let back: Value = serde_json::from_str(&p.canonical_json()).expect("json");
    assert_eq!(back, fixture());
    let mut v = fixture();
    v["tasks"][0]["hint"] = json!("A different hint.");
    assert_ne!(
        Pack::parse(&v.to_string()).expect("valid").digest(),
        p.digest()
    );
}

#[test]
fn next_task_follows_the_dependency_chain() {
    let p = Pack::parse(FIXTURE).expect("valid");
    let mut solved = BTreeSet::new();
    let mut current = tid("shift");
    let mut path = vec![current.clone()];
    loop {
        solved.insert(current.clone());
        match p.next_task(&current, &solved) {
            Some(next) => {
                current = next.clone();
                path.push(current.clone());
            }
            None => break,
        }
    }
    assert_eq!(path, ["shift", "steep", "flip", "wide"].map(tid));
    // Nothing unlocks a task whose prerequisite is unsolved.
    assert_eq!(
        p.next_task(&tid("steep"), &BTreeSet::new()),
        Some(&tid("shift"))
    );
}

#[test]
fn rejects_unknown_schema_versions_first() {
    for schema in [
        json!(3),
        json!(0),
        json!("1"),
        json!(1.5),
        json!(null),
        json!(-2),
    ] {
        let mut v = fixture();
        v["schema"] = schema.clone();
        v["future_field"] = json!(true);
        assert!(
            matches!(
                Pack::parse(&v.to_string()),
                Err(PackError::UnsupportedSchema { .. })
            ),
            "schema {schema}"
        );
    }
    let mut v = fixture();
    v.as_object_mut().expect("object").remove("schema");
    assert!(matches!(
        Pack::parse(&v.to_string()),
        Err(PackError::Shape { .. })
    ));
}

#[test]
fn rejects_unknown_and_executable_fields() {
    let mut v = fixture();
    v["tasks"][1]["script"] = json!("alert(1)");
    match Pack::parse(&v.to_string()) {
        Err(PackError::Shape { message }) => assert!(message.contains("script"), "{message}"),
        other => panic!("expected Shape, got {other:?}"),
    }
    let mut v = fixture();
    v["onload"] = json!("x");
    assert!(matches!(
        Pack::parse(&v.to_string()),
        Err(PackError::Shape { .. })
    ));
}

#[test]
fn rejects_duplicate_tasks() {
    let mut v = fixture();
    let copy = v["tasks"][0].clone();
    v["tasks"].as_array_mut().expect("array").push(copy);
    let issues = issues_of(&v);
    assert!(has(
        &issues,
        Some(4),
        "id",
        |k| matches!(k, IssueKind::DuplicateTask { id } if id == "shift")
    ));
}

#[test]
fn rejects_dependency_order_violations() {
    // Swap the first two tasks: `steep` now requires `shift`, which comes later.
    let mut v = fixture();
    v["tasks"].as_array_mut().expect("array").swap(0, 1);
    let issues = issues_of(&v);
    assert!(has(
        &issues,
        Some(0),
        "requires",
        |k| matches!(k, IssueKind::PrerequisiteOrder { id } if id == "shift")
    ));

    let mut v = fixture();
    v["tasks"][2]["requires"] = json!(["missing"]);
    assert!(has(&issues_of(&v), Some(2), "requires", |k| matches!(
        k,
        IssueKind::UnknownPrerequisite { .. }
    )));

    let mut v = fixture();
    v["tasks"][1]["requires"] = json!(["steep"]);
    assert!(has(&issues_of(&v), Some(1), "requires", |k| *k
        == IssueKind::SelfPrerequisite));

    let mut v = fixture();
    v["tasks"][2]["requires"] = json!(["shift", "shift"]);
    assert!(has(&issues_of(&v), Some(2), "requires", |k| matches!(
        k,
        IssueKind::DuplicatePrerequisite { .. }
    )));

    // A cycle is impossible to express: one side always violates the order.
    let mut v = fixture();
    v["tasks"][0]["requires"] = json!(["steep"]);
    assert!(has(&issues_of(&v), Some(0), "requires", |k| matches!(
        k,
        IssueKind::PrerequisiteOrder { .. }
    )));
}

#[test]
fn rejects_out_of_bounds_and_non_integer_values() {
    let cases = [
        (json!([7, 2, -1]), "a2"),
        (json!([-7, 2, -1]), "a2"),
        (json!([2, 4, -1]), "h"),
        (json!([2, 2, -4]), "k"),
    ];
    for (goal, param) in cases {
        let mut v = fixture();
        v["tasks"][3]["goal"] = goal.clone();
        let issues = issues_of(&v);
        assert!(
            has(
                &issues,
                Some(3),
                "goal",
                |k| matches!(k, IssueKind::Scene(SceneError::OutOfBounds { param: p, .. }) if *p == param)
            ),
            "{goal}: {issues:?}"
        );
    }
    let mut v = fixture();
    v["tasks"][0]["start"] = json!([2, 0.5, 1]);
    assert!(has(&issues_of(&v), Some(0), "start", |k| matches!(
        k,
        IssueKind::Scene(SceneError::NotInteger { param: "h", .. })
    )));

    let mut v = fixture();
    v["tasks"][0]["goal"] = json!([2, 2]);
    assert!(has(&issues_of(&v), Some(0), "goal", |k| matches!(
        k,
        IssueKind::Scene(SceneError::WrongArity { .. })
    )));

    let mut v = fixture();
    v["tasks"][0]["goal"] = json!([0, 2, -1]);
    assert!(has(&issues_of(&v), Some(0), "goal", |k| *k
        == IssueKind::DegenerateGoal));

    let mut v = fixture();
    v["tasks"][0]["goal"] = v["tasks"][0]["start"].clone();
    assert!(has(&issues_of(&v), Some(0), "goal", |k| *k
        == IssueKind::StartEqualsGoal));

    let mut v = fixture();
    v["tasks"][0]["goal"] = json!([2, 2, 1e300]);
    assert!(has(&issues_of(&v), Some(0), "goal", |k| matches!(
        k,
        IssueKind::Scene(SceneError::OutOfBounds { .. })
    )));
}

#[test]
fn rejects_pack_level_problems_and_collects_all_issues() {
    let mut v = fixture();
    v["rev"] = json!(0);
    v["scene"] = json!("teleport");
    v["locale"] = json!("English");
    v["id"] = json!("bad id");
    v["title"] = json!("");
    let issues = issues_of(&v);
    assert!(has(&issues, None, "rev", |k| *k == IssueKind::ZeroRevision));
    assert!(has(&issues, None, "scene", |k| matches!(
        k,
        IssueKind::UnknownScene { .. }
    )));
    assert!(has(&issues, None, "locale", |k| matches!(
        k,
        IssueKind::InvalidLocale { .. }
    )));
    assert!(has(&issues, None, "id", |k| matches!(
        k,
        IssueKind::InvalidId(_)
    )));
    assert!(has(&issues, None, "title", |k| *k == IssueKind::EmptyText));
    assert_eq!(issues.len(), 5, "{issues:?}");
    let shown = PackError::Invalid { issues }.to_string();
    assert!(
        shown.contains("rev: revision must be at least 1"),
        "{shown}"
    );

    let mut v = fixture();
    v["rev"] = json!(-1);
    assert!(matches!(
        Pack::parse(&v.to_string()),
        Err(PackError::Shape { .. })
    ));

    let mut v = fixture();
    v["tasks"] = json!([]);
    assert!(has(&issues_of(&v), None, "tasks", |k| *k == IssueKind::NoTasks));
}

#[test]
fn enforces_size_depth_and_task_limits() {
    let big = format!("{{\"pad\":\"{}\"}}", "x".repeat(600 * 1024));
    assert!(matches!(
        Pack::parse(&big),
        Err(PackError::Limit(LimitError::TooLarge { .. }))
    ));
    let deep = format!("{}{}", "[".repeat(17), "]".repeat(17));
    assert!(matches!(
        Pack::parse(&deep),
        Err(PackError::Limit(LimitError::TooDeep { max: 16 }))
    ));
    let mut v = fixture();
    let tasks: Vec<Value> = (0..=MAX_TASKS)
        .map(|i| {
            json!({"id": format!("t{i}"), "requires": [], "start": [2, -1, 1], "goal": [2, 2, -1],
                   "title": "T", "prompt": "P", "hint": "H"})
        })
        .collect();
    v["tasks"] = json!(tasks);
    assert!(has(&issues_of(&v), None, "tasks", |k| matches!(
        k,
        IssueKind::TooManyTasks { count: 101, .. }
    )));
    assert!(matches!(
        Pack::parse("not json"),
        Err(PackError::Syntax { line: 1, .. })
    ));
    assert!(matches!(Pack::parse("[1,2]"), Err(PackError::Shape { .. })));
}
