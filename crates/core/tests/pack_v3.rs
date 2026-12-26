//! Pack schema 3 (tutor pedagogy WP-06a): what a task is for, skills, hypotheses and
//! families are read and written in a canonical form; schemas 1 and 2 are untouched;
//! schema 3 is read only where the caller asks for it; every name of a computation
//! comes from the closed list of the core; sizes are bounded.

use atlas_core::pack::family::{
    AnswerSpec, Capability, Grading, Interaction, Objective, Role, VariantKey,
};
use atlas_core::pack::oracle::{Measure, Rule};
use atlas_core::pack::{CheckOptions, Pack, PackError, all_codes};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const SYNTHETIC: &str = include_str!("../../../packs/fixtures/v3/synthetic.json");

fn synthetic() -> Value {
    serde_json::from_str(SYNTHETIC).expect("fixture is JSON")
}

fn parse(v: &Value) -> Result<Pack, PackError> {
    Pack::parse_with(&v.to_string(), &CheckOptions::AUTHORED)
}

fn problems(v: &Value) -> Vec<(String, String)> {
    Pack::check_with(&v.to_string(), &CheckOptions::AUTHORED)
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

/// The built-in packs keep the digests they had before schema 3 existed (ARC-03). A pack that
/// changed since is pinned twice: its retired body, byte for byte, and the current one.
#[test]
fn builtin_digests_are_what_they_were() {
    let pinned = [
        (
            "retired/binary-search.r1",
            "fe64841840fb067dfc91f8a1d6216ea4932b9f4c50c9197e70fab82d2350e255",
        ),
        (
            "harmonic",
            "f8ac5956fa05696e3ac28240c48dc30b3b0315974c9541794f99f5dfb2decc62",
        ),
        (
            "ohm",
            "affc204ba097e15d3d462888ac6ea3abd8b2c1d505daf63a6fd95b66e9523ec1",
        ),
        (
            "retired/parabola.r1",
            "b37b81ac0bd98bae636c36aa915f7869182ac2ed4dbd0d5e598c28495671f6ee",
        ),
        (
            "retired/powers-of-two.r1",
            "39b1909b338cb7c1c8f257c74c5449ebc5b9f3e26628e568c122c73d0b7b3580",
        ),
        (
            "sine",
            "848f978df05b8dcbf178e2b5c0cb0e18b792dbf4618c9dde66550361ec3e34e3",
        ),
        (
            "retired/slope.r1",
            "794703e89fe351729a5b9f6f41fc1460eeff2838f494538123a43a8cd1d51369",
        ),
        (
            "binary-search",
            "fd8b87c4ad786fb5167fb18c5b0f53ed76a00456fb08f358fed23c85324a79fc",
        ),
        (
            "parabola",
            "07f94c6e3771b1b793ac8f89d8cb457359f1b261f2d1e68636bb008433c72943",
        ),
        (
            "powers-of-two",
            "69a98af090da13eb36ef198f865e66423fa21bcd3dd2148ad91e8088bbba67a8",
        ),
        (
            "slope",
            "23a78432d427fb081a3a10bce4adabf012fae82f134e1c543297eda331319886",
        ),
    ];
    for (name, digest) in pinned {
        let path = format!("{}/../../packs/{name}.json", env!("CARGO_MANIFEST_DIR"));
        let text = std::fs::read_to_string(&path).expect("built-in pack");
        let pack = Pack::parse(&text).expect("valid");
        assert_eq!(pack.digest(), digest, "{name}");
        assert_eq!(pack.schema(), 2, "{name}");
        // A task of schema 2 serializes exactly as before: no schema 3 field appears
        // in a session snapshot that holds it.
        for task in pack.tasks() {
            assert!(task.meta.is_default());
            let v = serde_json::to_value(task).unwrap();
            assert!(v.get("meta").is_none(), "{name}/{}", task.id);
        }
    }
}

/// Schema 3 is not read unless the caller asks: importing and loading stored packs use
/// the default profile, so they refuse it; a drafted pack stays on schema 2.
#[test]
fn schema_three_is_read_only_on_request() {
    for options in [CheckOptions::default(), CheckOptions::GENERATED] {
        let err = Pack::parse_with(SYNTHETIC, &options).unwrap_err();
        assert_eq!(err.code(), "unsupported_schema");
    }
    let both = CheckOptions {
        generated: true,
        schema3: true,
        ..CheckOptions::default()
    };
    assert_eq!(
        Pack::parse_with(SYNTHETIC, &both).unwrap_err().code(),
        "unsupported_schema"
    );
    assert!(!Pack::check(SYNTHETIC).valid);
    let report = Pack::check_with(SYNTHETIC, &CheckOptions::AUTHORED);
    assert!(report.valid, "{:?}", report.problems);
    assert_eq!(report.schema, Some(3));
}

/// `parse(canonical_json(p)) == p`, the canonical text is a fixed point, and neither
/// formatting nor the order of keys changes the digest (ARC-03).
#[test]
fn canonical_json_round_trips_and_the_digest_is_stable() {
    let pack = parse(&synthetic()).expect("valid");
    let canonical = pack.canonical_json();
    let again = Pack::parse_with(&canonical, &CheckOptions::AUTHORED).expect("canonical parses");
    assert_eq!(again, pack);
    assert_eq!(again.canonical_json(), canonical);
    assert_eq!(again.digest(), pack.digest());

    // Pretty-printed with keys in another order.
    fn reversed(v: &Value) -> Value {
        match v {
            Value::Object(m) => {
                let mut keys: Vec<&String> = m.keys().collect();
                keys.reverse();
                Value::Object(
                    keys.into_iter()
                        .map(|k| (k.clone(), reversed(&m[k])))
                        .collect(),
                )
            }
            Value::Array(a) => Value::Array(a.iter().map(reversed).collect()),
            other => other.clone(),
        }
    }
    let pretty = serde_json::to_string_pretty(&reversed(&synthetic())).unwrap();
    let third = Pack::parse_with(&pretty, &CheckOptions::AUTHORED).expect("valid");
    assert_eq!(third.digest(), pack.digest());

    // The serialized pack is the canonical document.
    let ser: Value = serde_json::to_value(&pack).unwrap();
    assert_eq!(ser["schema"], 3);
    assert_eq!(
        Pack::parse_with(&ser.to_string(), &CheckOptions::AUTHORED).unwrap(),
        pack
    );

    // A change of content changes the digest.
    let mut other = synthetic();
    other["families"][0]["prompt"] = json!("Order {xs} and zero.");
    assert_ne!(parse(&other).unwrap().digest(), pack.digest());
}

#[test]
fn what_a_task_is_for_has_defaults_and_is_read() {
    let pack = parse(&synthetic()).expect("valid");
    let task = |id: &str| pack.tasks().iter().find(|t| t.id.as_str() == id).unwrap();

    let plain = &task("compare-two").meta;
    assert_eq!(plain.skill.as_deref(), Some("number-line"));
    assert_eq!(
        (
            plain.objective,
            plain.interaction,
            plain.grading,
            plain.role
        ),
        (
            Objective::Recall,
            Interaction::Direct,
            Grading::Graded,
            Role::Lesson
        )
    );
    assert!(plain.open.is_empty() && plain.context.is_none());
    assert_eq!(
        plain.ladder.focus.as_deref(),
        Some("Look at which side of zero each number is on.")
    );
    assert_eq!(plain.ladder.examples.len(), 1);
    assert_eq!(plain.ladder.steps.len(), 2);

    let far = &task("compare-far").meta;
    assert_eq!(
        (far.objective, far.interaction, far.grading, far.role),
        (
            Objective::Measure,
            Interaction::Predict,
            Grading::Formative,
            Role::Practice
        )
    );
    assert_eq!(
        task("see-the-line").meta.open,
        vec![Capability::Geometry, Capability::Readout]
    );
    let reserve = &task("reserve-thermometer").meta;
    assert_eq!(reserve.role, Role::Reserve);
    assert_eq!(reserve.context.as_deref(), Some("thermometer"));

    assert_eq!(pack.skills().len(), 3);
    assert_eq!(pack.skills()[1].requires, vec!["number-line".to_owned()]);
    let tags: Vec<&str> = pack.hypotheses().iter().map(|h| h.tag.as_str()).collect();
    assert_eq!(
        tags,
        [
            "ignores-sign",
            "counts-from-bottom",
            "left-means-negative",
            "by-eye"
        ]
    );
    assert_eq!(pack.hypotheses()[0].rule, Some(Rule::Abs));
    assert_eq!(pack.hypotheses()[1].rule, Some(Rule::Offset { by: 100 }));
    assert_eq!(
        pack.hypotheses()[2].rule,
        Some(Rule::Measure {
            of: Measure::SineLeftNegative
        })
    );
    assert_eq!(pack.hypotheses()[3].rule, None);
    assert_eq!(pack.hypotheses()[3].probe.len(), 2);

    let order = &pack.families()[0];
    assert!(order.primary);
    assert_eq!(order.meta.skill.as_deref(), Some("signed-order"));
    assert_eq!(order.params["xs"].len(), 8);
    assert!(matches!(order.variant_key, VariantKey::Normalized { .. }));
    assert!(matches!(
        &order.answer,
        AnswerSpec::Sequence { by: Measure::Identity, separator: Some(s), .. } if s.key == "zero"
    ));
    let reduce = &pack.families()[3];
    assert!(!reduce.primary);
    assert!(matches!(
        &reduce.answer,
        AnswerSpec::Composite { parts } if parts.len() == 2 && parts[1].given && !parts[0].given
    ));
    assert_eq!(pack.families()[2].legacy_ids.len(), 1);
}

/// Schema 2 does not learn the fields of schema 3, and schema 3 keeps refusing
/// unknown ones.
#[test]
fn the_schemas_do_not_leak_into_each_other() {
    let v2 = json!({
        "schema": 2, "id": "test.pack", "rev": 1, "locale": "en", "title": "T",
        "goals": ["a"], "skills": [{"id": "s", "title": "S"}],
        "tasks": [{"id": "a", "skill": "s", "title": "A", "prompt": "P", "hint": "H",
                   "answer": {"kind": "integer", "value": 7}}]
    });
    let found: Vec<(String, String)> = Pack::check(&v2.to_string())
        .problems
        .into_iter()
        .map(|p| (p.code.to_owned(), p.path))
        .collect();
    assert!(
        found.contains(&("unknown_field".into(), "/skills".into())),
        "{found:?}"
    );
    assert!(found.contains(&("unknown_field".into(), "/tasks/0/skill".into())));

    let mut v = synthetic();
    v["tasks"][0]["trust"] = json!("authored");
    assert_issue(&v, "unknown_field", "/tasks/0/trust");
    let mut v = synthetic();
    v["families"][0]["secret"] = json!(["x"]);
    assert_issue(&v, "unknown_field", "/families/0/secret");
    let mut v = synthetic();
    v["trust"] = json!("authored");
    assert_issue(&v, "unknown_field", "/trust");
}

#[test]
fn skills_are_declared_and_referenced_consistently() {
    let mut v = synthetic();
    v.as_object_mut().unwrap().remove("skills");
    assert_issue(&v, "missing_field", "/skills");

    let mut v = synthetic();
    v["tasks"][0].as_object_mut().unwrap().remove("skill");
    assert_issue(&v, "missing_field", "/tasks/0/skill");

    let mut v = synthetic();
    v["tasks"][0]["skill"] = json!("nope");
    assert_issue(&v, "unknown_skill", "/tasks/0/skill");

    let mut v = synthetic();
    v["families"][1]["skill"] = json!("nope");
    assert_issue(&v, "unknown_skill", "/families/1/skill");

    let mut v = synthetic();
    v["hypotheses"][0]["skill"] = json!("nope");
    assert_issue(&v, "unknown_skill", "/hypotheses/0/skill");

    let mut v = synthetic();
    v["skills"][2]["id"] = json!("number-line");
    assert_issue(&v, "duplicate_entry", "/skills/2/id");

    let mut v = synthetic();
    v["skills"][1]["requires"] = json!(["missing"]);
    assert_issue(&v, "unknown_skill", "/skills/1/requires/0");

    let mut v = synthetic();
    v["skills"][0]["requires"] = json!(["signed-order"]);
    assert_issue(&v, "prerequisite_cycle", "/skills/0/requires");

    // One primary form per skill (PCK-15).
    let mut v = synthetic();
    v["families"][1]["primary"] = json!(true);
    assert_issue(&v, "duplicate_entry", "/families/1/primary");

    // An old task's history belongs to one family.
    let mut v = synthetic();
    v["families"][3]["legacy_ids"] = json!(["old-order"]);
    assert_issue(&v, "duplicate_entry", "/families/3/legacy_ids/0");
}

#[test]
fn roles_and_contexts_agree() {
    let mut v = synthetic();
    v["tasks"][3].as_object_mut().unwrap().remove("context");
    assert_issue(&v, "reserve_context", "/tasks/3/context");
    let mut v = synthetic();
    v["tasks"][0]["context"] = json!("anything");
    assert_issue(&v, "reserve_context", "/tasks/0/context");
    for (field, bad) in [
        ("role", "exam"),
        ("objective", "explore"),
        ("interaction", "chat"),
        ("evidence", "strong"),
    ] {
        let mut v = synthetic();
        v["tasks"][0][field] = json!(bad);
        assert_issue(&v, "unknown_name", &format!("/tasks/0/{field}"));
    }
    let mut v = synthetic();
    v["tasks"][2]["open"] = json!(["geometry", "answer"]);
    assert_issue(&v, "unknown_name", "/tasks/2/open/1");
    let mut v = synthetic();
    v["tasks"][2]["open"] = json!(["geometry", "geometry"]);
    assert_issue(&v, "duplicate_entry", "/tasks/2/open/1");

    // Only a lesson task must lead to a goal; a lesson task that does not is an orphan.
    let mut v = synthetic();
    v["tasks"][2].as_object_mut().unwrap().remove("role");
    assert_issue(&v, "orphan_task", "/tasks/2");
}

/// Nothing in a pack is code: every computation is a name from the closed list, and a
/// name outside it is refused.
#[test]
fn computations_are_names_from_a_closed_list() {
    let cases: [(&str, Value, &str); 9] = [
        (
            "/families/0/answer/oracle/of",
            json!("eval"),
            "unknown_name",
        ),
        (
            "/families/0/answer/oracle/name",
            json!("sign_of"),
            "unknown_name",
        ),
        (
            "/families/0/variant_key/name",
            json!("x => x"),
            "unknown_name",
        ),
        (
            "/families/3/derive/angle/name",
            json!("ref + 180"),
            "unknown_name",
        ),
        ("/hypotheses/0/rule/name", json!("negate"), "unknown_name"),
        ("/hypotheses/2/rule/of", json!("sin(x)"), "unknown_name"),
        (
            "/families/0/answer/kind",
            json!("expression"),
            "unknown_answer_kind",
        ),
        (
            "/families/0/answer/oracle/args/0",
            json!("ys"),
            "unknown_name",
        ),
        (
            "/families/1/answer/oracle/args/0",
            json!("y"),
            "unknown_name",
        ),
    ];
    for (path, value, code) in cases {
        let mut v = synthetic();
        *v.pointer_mut(path).unwrap_or_else(|| panic!("{path}")) = value;
        assert_issue(&v, code, path);
    }
    // A string where an oracle object is expected is not a mini-language.
    let mut v = synthetic();
    v["families"][0]["answer"]["oracle"] = json!("order_by(identity, xs)");
    assert_issue(&v, "wrong_type", "/families/0/answer/oracle");
    // A list parameter cannot feed a whole-number oracle and the reverse.
    let mut v = synthetic();
    v["families"][3]["derive"]["angle"]["args"] = json!(["ref", "nope"]);
    assert_issue(&v, "unknown_name", "/families/3/derive/angle/args/1");
    let mut v = synthetic();
    v["families"][3]["derive"]["angle"]["args"] = json!(["ref"]);
    assert_issue(&v, "too_few_items", "/families/3/derive/angle/args");
}

#[test]
fn a_hypothesis_has_exactly_one_way_to_be_told_apart() {
    let mut v = synthetic();
    v["hypotheses"][0]["probe"] = json!(["compare-two", "compare-far"]);
    assert_issue(&v, "one_of_fields", "/hypotheses/0");
    let mut v = synthetic();
    v["hypotheses"][3].as_object_mut().unwrap().remove("probe");
    assert_issue(&v, "one_of_fields", "/hypotheses/3");
    let mut v = synthetic();
    v["hypotheses"][3]["probe"] = json!(["compare-two"]);
    assert_issue(&v, "too_few_items", "/hypotheses/3/probe");
    let mut v = synthetic();
    v["hypotheses"][3]["probe"] = json!(["compare-two", "missing"]);
    assert_issue(&v, "unknown_task", "/hypotheses/3/probe/1");
    let mut v = synthetic();
    v["hypotheses"][1]["tag"] = json!("ignores-sign");
    assert_issue(&v, "duplicate_entry", "/hypotheses/1/tag");
}

#[test]
fn templates_name_only_what_the_family_has() {
    let mut v = synthetic();
    v["families"][0]["prompt"] = json!("Order {ys}.");
    assert_issue(&v, "unknown_name", "/families/0/prompt");
    let mut v = synthetic();
    v["families"][0]["prompt"] = json!("Order {xs.");
    assert_issue(&v, "template_invalid", "/families/0/prompt");
    // The answer may appear in a solution step and nowhere else.
    for field in ["prompt", "hint"] {
        let mut v = synthetic();
        v["families"][0][field] = json!("It is {answer}.");
        assert_issue(&v, "unknown_name", &format!("/families/0/{field}"));
    }
    let mut v = synthetic();
    v["families"][0]["ladder"]["focus"] = json!("Start with {below}.");
    assert_issue(&v, "unknown_name", "/families/0/ladder/focus");
    let mut v = synthetic();
    v["families"][0]["answer"]["item"] = json!("number");
    assert_issue(&v, "template_invalid", "/families/0/answer/item");
    // A parameter cannot shadow the names of the answer.
    let mut v = synthetic();
    v["families"][1]["params"]["answer"] = json!({"values": [1]});
    assert_issue(&v, "invalid_key", "/families/1/params/answer");
    // An example names the instance it works through by the family's own parameters.
    let mut v = synthetic();
    v["families"][0]["ladder"]["examples"][1]["params"] = json!({"zs": [1, 2]});
    assert_issue(
        &v,
        "unknown_name",
        "/families/0/ladder/examples/1/params/zs",
    );
    // A task's ladder holds plain text; `params` belongs to a family's examples.
    let mut v = synthetic();
    v["tasks"][0]["ladder"]["examples"][0]["params"] = json!({});
    assert_issue(&v, "unknown_field", "/tasks/0/ladder/examples/0/params");
}

#[test]
fn sizes_are_bounded() {
    // 17 x 16 = 272 instances: more than the core enumerates.
    let mut v = synthetic();
    v["families"][3]["params"]["ref"]["values"] = json!((1..=17).collect::<Vec<i64>>());
    v["families"][3]["params"]["quadrant"]["values"] = json!((1..=16).collect::<Vec<i64>>());
    assert_issue(&v, "family_too_large", "/families/3/params");

    let mut v = synthetic();
    v["families"][1]["params"]["x"]["values"] = json!((0..300).collect::<Vec<i64>>());
    assert_issue(&v, "too_many_items", "/families/1/params/x/values");

    let mut v = synthetic();
    v["families"][0]["params"]["xs"]["values"][0] = json!([1, 2, 3, 4, 5, 6, 7, 8, 9]);
    assert_issue(&v, "too_many_items", "/families/0/params/xs/values/0");

    let mut v = synthetic();
    v["families"][1]["params"]["x"]["values"][0] = json!(2_000_000);
    assert_issue(&v, "number_out_of_range", "/families/1/params/x/values/0");
    let mut v = synthetic();
    v["families"][1]["params"]["x"]["values"][0] = json!(1.5);
    assert_issue(&v, "not_an_integer", "/families/1/params/x/values/0");
    let mut v = synthetic();
    v["families"][1]["params"]["x"]["values"][1] = json!([1, 2]);
    assert_issue(&v, "wrong_type", "/families/1/params/x/values/1");
    let mut v = synthetic();
    v["families"][1]["params"]["x"]["values"][1] = json!(-9);
    assert_issue(&v, "duplicate_entry", "/families/1/params/x/values/1");

    let many = |n: usize, f: &dyn Fn(usize) -> Value| Value::Array((0..n).map(f).collect());
    let mut v = synthetic();
    v["skills"] = many(33, &|i| json!({"id": format!("s{i}"), "title": "S"}));
    assert_issue(&v, "too_many_items", "/skills");
    let mut v = synthetic();
    let family = v["families"][1].clone();
    v["families"] = many(17, &|i| {
        let mut f = family.clone();
        f["id"] = json!(format!("f{i}"));
        f
    });
    assert_issue(&v, "too_many_items", "/families");
    let mut v = synthetic();
    let h = v["hypotheses"][0].clone();
    v["hypotheses"] = many(33, &|i| {
        let mut h = h.clone();
        h["tag"] = json!(format!("t{i}"));
        h
    });
    assert_issue(&v, "too_many_items", "/hypotheses");
    let mut v = synthetic();
    v["families"][0]["ladder"]["solution_steps"] = many(13, &|_| json!("A step."));
    assert_issue(&v, "too_many_items", "/families/0/ladder/solution_steps");

    // The identifier of a family leaves room for the instance suffix (ARC-12).
    let mut v = synthetic();
    v["families"][1]["id"] = json!("f".repeat(51));
    assert!(parse(&v).is_ok(), "{:?}", problems(&v));
    v["families"][1]["id"] = json!("f".repeat(52));
    assert_issue(&v, "family_id_too_long", "/families/1/id");
    // A family and a task do not share an identifier.
    let mut v = synthetic();
    v["families"][1]["id"] = json!("compare-two");
    assert_issue(&v, "duplicate_entry", "/families/1/id");
}

/// Every new code is in the documented list and has its row in docs/packs.md.
#[test]
fn every_new_code_is_documented() {
    let docs = include_str!("../../../docs/packs.md");
    for code in [
        "unknown_skill",
        "unknown_task",
        "duplicate_entry",
        "unknown_name",
        "one_of_fields",
        "reserve_context",
        "family_too_large",
        "family_id_too_long",
        "template_invalid",
        "reserve_referenced",
        "instance_undefined",
        "instance_not_distinguishing",
        "instance_collision",
    ] {
        assert!(all_codes().contains(&code), "{code}");
        assert!(
            docs.contains(&format!("| `{code}` |")),
            "{code} has no docs row"
        );
    }
}

/// Garbage in every new place is refused with a documented code and never panics.
#[test]
fn malformed_schema_three_never_panics() {
    let junk = [
        json!(null),
        json!(7),
        json!("x"),
        json!([]),
        json!({}),
        json!([[[]]]),
        json!({"name": {"name": 1}}),
        json!(-1e300),
    ];
    let paths = [
        "/skills",
        "/skills/0",
        "/skills/1/requires",
        "/hypotheses",
        "/hypotheses/0",
        "/hypotheses/0/rule",
        "/hypotheses/3/probe",
        "/families",
        "/families/0",
        "/families/0/params",
        "/families/0/params/xs",
        "/families/0/params/xs/values",
        "/families/0/variant_key",
        "/families/0/answer",
        "/families/0/answer/oracle",
        "/families/0/answer/separator",
        "/families/0/ladder",
        "/families/0/ladder/examples",
        "/families/0/ladder/examples/1/params",
        "/families/1/answer/options",
        "/families/1/answer/signs",
        "/families/3/derive",
        "/families/3/derive/angle",
        "/families/3/answer/parts",
        "/families/3/answer/parts/0",
        "/families/2/legacy_ids",
        "/tasks/0/skill",
        "/tasks/2/open",
        "/tasks/0/ladder",
        "/tasks/3/context",
    ];
    let known = all_codes();
    let mut refused: BTreeMap<&str, usize> = BTreeMap::new();
    for path in paths {
        for j in &junk {
            let mut v = synthetic();
            let Some(slot) = v.pointer_mut(path) else {
                // `legacy_ids` is absent on the family this path names: add it.
                let (parent, key) = path.rsplit_once('/').unwrap();
                v.pointer_mut(parent).unwrap()[key] = j.clone();
                let report = Pack::check_with(&v.to_string(), &CheckOptions::AUTHORED);
                for p in &report.problems {
                    assert!(known.contains(&p.code), "{path}: {}", p.code);
                }
                continue;
            };
            *slot = j.clone();
            let report = Pack::check_with(&v.to_string(), &CheckOptions::AUTHORED);
            for p in &report.problems {
                assert!(known.contains(&p.code), "{path}: {}", p.code);
            }
            if !report.valid {
                *refused.entry(path).or_default() += 1;
            }
        }
    }
    // Each place refuses most of the junk (an empty list or object is valid in a few).
    for path in paths {
        assert!(
            refused.get(path).copied().unwrap_or(0) >= 5,
            "{path}: {refused:?}"
        );
    }
}

/// Contradictions inside a family that are caught before any instance is built.
#[test]
fn a_family_is_checked_against_itself() {
    // Each sign has its own option.
    let mut v = synthetic();
    v["families"][1]["answer"]["signs"]["negative"] = json!("pos");
    assert_issue(&v, "duplicate_entry", "/families/1/answer/signs");
    let mut v = synthetic();
    v["families"][1]["answer"]["signs"]["zero"] = json!("neg");
    assert_issue(&v, "duplicate_entry", "/families/1/answer/signs");
    let mut v = synthetic();
    v["families"][1]["answer"]["signs"]["zero"] = json!("nothing");
    assert_issue(&v, "unknown_key", "/families/1/answer/signs/zero");
    // The two sides of an answer exist only for an ordering with a separator.
    let mut v = synthetic();
    v["families"][3]["ladder"]["solution_steps"] = json!(["Below: {below}."]);
    assert_issue(&v, "unknown_name", "/families/3/ladder/solution_steps/0");
    let mut v = synthetic();
    v["families"][0]["answer"]
        .as_object_mut()
        .unwrap()
        .remove("separator");
    assert_issue(&v, "unknown_name", "/families/0/ladder/solution_steps/0");
    // An example names an instance by every enumerated parameter, not a derived one.
    let mut v = synthetic();
    v["families"][3]["ladder"]["examples"][0]["params"] = json!({"angle": 200});
    assert_issue(
        &v,
        "unknown_name",
        "/families/3/ladder/examples/0/params/angle",
    );
    let mut v = synthetic();
    v["families"][3]["ladder"]["examples"][0]["params"] = json!({"ref": 20});
    assert_issue(&v, "too_few_items", "/families/3/ladder/examples/0/params");
    // A structure key names a parameter once.
    let mut v = synthetic();
    v["families"][3]["variant_key"] = json!(["ref", "ref"]);
    assert_issue(&v, "duplicate_entry", "/families/3/variant_key/1");
    // The families of one pack have at most 1024 instances together.
    let mut v = synthetic();
    let mut family = v["families"][1].clone();
    family["params"]["x"]["values"] = json!((1..=256).collect::<Vec<i64>>());
    family["answer"]["signs"]
        .as_object_mut()
        .unwrap()
        .remove("zero");
    v["families"] = Value::Array(
        (0..5)
            .map(|i| {
                let mut f = family.clone();
                f["id"] = json!(format!("big{i}"));
                f
            })
            .collect(),
    );
    assert_issue(&v, "family_too_large", "/families");
}
