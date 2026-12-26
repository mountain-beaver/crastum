//! Families and their instances (tutor pedagogy WP-06b): stable identifiers, a session
//! on an instance that is saved, restored and verified (ARC-01), the two components of
//! an ordering with a separator and the tags of wrong rules (E-13), grades on the
//! primary and on a diagnostic form (E-11, E-12), what an instance tells apart (E-20),
//! structure keys (E-21), instances kept back for delayed checks (E-22), identifier
//! length and collisions (ARC-12, VAL-07). Nothing here is specific to the sine: the
//! same machinery runs a family of plain numbers.

use atlas_core::answer::{Answer, Expected, InputSpec};
use atlas_core::model::{AttemptId, ClientEventId, Mode, SessionId, TaskId, UtcMillis};
use atlas_core::pack::family::{Components, Purpose, Seen, instance_id};
use atlas_core::pack::{CheckOptions, Pack, Task};
use atlas_core::params::Params;
use atlas_core::review::Grade;
use atlas_core::session::{Evidence, HintContent, Session, SessionError};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const SYNTHETIC: &str = include_str!("../../../packs/fixtures/v3/synthetic.json");

fn synthetic() -> Value {
    serde_json::from_str(SYNTHETIC).expect("fixture is JSON")
}

fn parse(v: &Value) -> Pack {
    Pack::parse_with(&v.to_string(), &CheckOptions::AUTHORED)
        .unwrap_or_else(|e| panic!("{:?}", e.problems()))
}

fn pack() -> Pack {
    parse(&synthetic())
}

fn problems(v: &Value) -> Vec<(String, String)> {
    Pack::check_with(&v.to_string(), &CheckOptions::AUTHORED)
        .problems
        .into_iter()
        .map(|p| (p.code.to_owned(), p.path))
        .collect()
}

fn ev(s: &str) -> ClientEventId {
    ClientEventId::new(s).expect("id")
}

fn seq(keys: &[&str]) -> Answer {
    Answer::Sequence {
        keys: keys.iter().map(|k| (*k).to_owned()).collect(),
    }
}

/// The instance of `family` whose list parameter `name` is `values`.
fn by_list<'a>(pack: &'a Pack, family: &str, name: &str, values: &[i64]) -> &'a Task {
    let params = BTreeMap::from([(
        name.to_owned(),
        atlas_core::pack::family::ParamValue::List(values.to_vec()),
    )]);
    let id = TaskId::new(instance_id(family, &params)).expect("id");
    pack.resolve(&id).expect("instance")
}

fn begin(pack: &Pack, task: &Task, mode: Mode) -> Session {
    Session::begin(SessionId::new("s-1").expect("id"), pack, &task.id, mode, 7).expect("session")
}

fn submit(s: &mut Session, event: &str, answer: Answer) -> bool {
    s.submit(
        ev(event),
        answer,
        AttemptId::new(format!("a-{event}")).expect("id"),
        UtcMillis(1_000),
    )
    .expect("graded")
    .receipt
    .correct
    .expect("guided shows the verdict")
}

/// The sine set of the specification: 65°, 155°, 220°, 350°.
fn sine_order(pack: &Pack) -> &Task {
    by_list(pack, "angle-sign.order", "angles", &[65, 155, 220, 350])
}

// ------------------------------------------------------------------ identity

#[test]
fn instances_are_enumerated_once_with_stable_unique_identifiers() {
    let a = pack();
    let b = parse(&serde_json::from_str(&a.canonical_json()).unwrap());
    assert_eq!(a.instances(), b.instances(), "generation is deterministic");
    // 8 + 7 + 4 + 9 instances.
    assert_eq!(a.instances().len(), 28);
    let ids: BTreeSet<&str> = a.instances().iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids.len(), 28);
    assert!(
        a.instances().windows(2).all(|w| w[0].id < w[1].id),
        "sorted"
    );
    for t in a.instances() {
        let i = t.instance().expect("instance data");
        // `<family>.<12 hex digits>`, computed from the family and the values only.
        assert_eq!(t.id.as_str(), instance_id(&i.family, &i.params));
        let (family, hash) = t.id.as_str().rsplit_once('.').unwrap();
        assert_eq!(family, i.family);
        assert!(hash.len() == 12 && hash.bytes().all(|b| b.is_ascii_hexdigit()));
        assert!(a.task(&t.id).is_none(), "an instance is not a listed task");
        assert_eq!(a.resolve(&t.id), Some(t));
        assert_eq!(t.meta.skill, a.family(family).unwrap().meta.skill);
        t.check_invariants().expect("a valid task");
    }
    // The identifier is a pinned function of the values: a change of the hash input
    // would silently orphan every stored record.
    assert_eq!(
        sine_order(&a).id.as_str(),
        instance_id(
            "angle-sign.order",
            &BTreeMap::from([(
                "angles".to_owned(),
                atlas_core::pack::family::ParamValue::List(vec![65, 155, 220, 350])
            )])
        )
    );
    assert_eq!(instance_id("f", &BTreeMap::new()), "f.96f38edd9394");
    // A fixed task still resolves, and an unknown identifier does not.
    assert!(a.resolve(&TaskId::new("compare-two").unwrap()).is_some());
    assert!(
        a.resolve(&TaskId::new("angle-sign.order.000000000000").unwrap())
            .is_none()
    );
}

/// Correcting the text of a family does not rename its instances (VAL-07, ARC-12).
#[test]
fn a_text_correction_keeps_the_identifiers() {
    let before = pack();
    let mut v = synthetic();
    v["families"][2]["prompt"] = json!("Put {angles|sin {}°} and 0 in order, lowest first.");
    v["families"][2]["hint"] = json!("A corrected hint.");
    v["families"][2]["title"] = json!("Another title");
    v["rev"] = json!(2);
    let after = parse(&v);
    assert_ne!(before.digest(), after.digest());
    let ids = |p: &Pack| -> Vec<String> {
        p.instances()
            .iter()
            .map(|t| t.id.as_str().to_owned())
            .collect()
    };
    assert_eq!(ids(&before), ids(&after));
    assert_ne!(sine_order(&before).prompt, sine_order(&after).prompt);
    // Another value is another instance.
    let mut v = synthetic();
    v["families"][2]["params"]["angles"]["values"][0] = json!([64, 155, 220, 350]);
    assert!(!ids(&parse(&v)).contains(&sine_order(&before).id.as_str().to_owned()));
}

/// A task with the identifier of an instance is refused (ARC-12).
#[test]
fn an_instance_identifier_cannot_be_taken_by_a_task() {
    let taken = sine_order(&pack()).id.as_str().to_owned();
    let mut v = synthetic();
    v["tasks"][1]["id"] = json!(taken);
    v["hypotheses"][3]["probe"][1] = json!(taken);
    assert!(
        problems(&v).contains(&("instance_collision".into(), "/families/2/params".into())),
        "{:?}",
        problems(&v)
    );
}

// ------------------------------------------------------------------ answers

/// Every instance: the key is graded correct, the shown order is never the key, each
/// wrong rule's answer is graded wrong, and the listed rules are exactly the
/// hypotheses of the skill that have a model and disagree.
#[test]
fn every_instance_has_a_checked_key_and_wrong_rule_answers() {
    let p = pack();
    for t in p.instances() {
        let key = t.answer.solution();
        assert!(t.answer.check(&key).unwrap().correct, "{}", t.id);
        for seed in 0..40 {
            if let (InputSpec::Sequence { items }, Expected::Sequence { order, .. }) =
                (t.answer.input(seed), &t.answer)
            {
                assert!(!items.iter().map(|i| &i.key).eq(order.iter()), "{}", t.id);
            }
        }
        let i = t.instance().unwrap();
        for r in &i.rules {
            assert!(
                !t.answer.check(&r.answer).unwrap().correct,
                "{} {}",
                t.id,
                r.tag
            );
            assert!(t.rule_tags(&r.answer).contains(&r.tag.as_str()));
            let h = p.hypotheses().iter().find(|h| h.tag == r.tag).unwrap();
            assert!(h.rule.is_some() && Some(&h.skill) == t.meta.skill.as_ref());
        }
        // A primary instance tells every modelled hypothesis of its skill apart.
        if i.primary {
            let want: Vec<&str> = p
                .hypotheses()
                .iter()
                .filter(|h| h.rule.is_some() && Some(&h.skill) == t.meta.skill.as_ref())
                .map(|h| h.tag.as_str())
                .collect();
            assert_eq!(i.distinguishes().collect::<Vec<_>>(), want, "{}", t.id);
        }
        assert!(t.rule_tags(&key).is_empty());
    }
}

/// E-13 on the set 65°, 155°, 220°, 350°.
#[test]
fn an_ordering_is_judged_by_sides_and_by_order() {
    let p = pack();
    let t = sine_order(&p);
    // (a) the key.
    let key = seq(&["v220", "v350", "zero", "v155", "v65"]);
    assert_eq!(t.answer.solution(), key);
    assert_eq!(
        t.components(&key),
        Some(Components {
            sides: true,
            order: true
        })
    );
    // (b) the four heights in the right order, zero first: only the sides fail.
    let zero_first = seq(&["zero", "v220", "v350", "v155", "v65"]);
    assert!(!t.answer.check(&zero_first).unwrap().correct);
    assert_eq!(
        t.components(&zero_first),
        Some(Components {
            sides: false,
            order: true
        })
    );
    // (c) every height on its side, the order inside a side wrong: only the order
    // fails, and no hypothesis about the sign is tagged.
    let swapped = seq(&["v350", "v220", "zero", "v65", "v155"]);
    assert_eq!(
        t.components(&swapped),
        Some(Components {
            sides: true,
            order: false
        })
    );
    assert!(t.rule_tags(&swapped).is_empty());
    // (d) the answer by the model of a hypothesis is tagged as possible.
    // Left means negative: 155° and 220° are on the left, so their heights count as
    // -sin 25° and -sin 40°; 65° and 350° count as +sin 65° and +sin 10°.
    let left = seq(&["v220", "v155", "zero", "v350", "v65"]);
    assert_eq!(t.rule_tags(&left), ["left-means-negative"]);
    assert!(!t.answer.check(&left).unwrap().correct);
    // An answer no rule gives has no tag.
    assert!(
        t.rule_tags(&seq(&["v65", "v155", "zero", "v220", "v350"]))
            .is_empty()
    );
    // Not an ordering of this task: no components.
    assert_eq!(t.components(&Answer::Integer { value: 1 }), None);
    assert_eq!(t.components(&seq(&["v220", "v350", "zero"])), None);
    let fixed = p
        .resolve(&TaskId::new("reserve-thermometer").unwrap())
        .unwrap();
    assert_eq!(
        fixed.components(&fixed.answer.solution()),
        None,
        "a task without a declared separator has no components"
    );

    // The session records the single matching tag in the attempt; the receipt shows no
    // cause, and the correction is not an independent success.
    let mut s = begin(&p, t, Mode::Guided);
    let sub = s
        .submit(ev("e1"), left, AttemptId::new("a1").unwrap(), UtcMillis(5))
        .unwrap();
    assert_eq!(sub.receipt.correct, Some(false));
    assert!(sub.receipt.misconception.is_none());
    assert_eq!(
        s.attempts()[0].misconception.as_deref(),
        Some("left-means-negative")
    );
}

/// E-13 (e): two rules give the same wrong answer; both are possible, neither is the
/// cause.
#[test]
fn two_rules_with_one_answer_are_both_possible() {
    let p = pack();
    // -7, -2, 3, 9: ignoring the sign gives 0, 2, 3, 7, 9; counting from another zero
    // gives 0 first and then the true order.
    let t = by_list(&p, "signed-order.order", "xs", &[-7, -2, 3, 9]);
    let from_bottom = seq(&["zero", "v-7", "v-2", "v3", "v9"]);
    let unsigned = seq(&["zero", "v-2", "v3", "v-7", "v9"]);
    assert_eq!(t.rule_tags(&from_bottom), ["counts-from-bottom"]);
    assert_eq!(t.rule_tags(&unsigned), ["ignores-sign"]);

    // All four positive is not allowed in a primary form, so build the coincidence in
    // a diagnostic family: for 2, 5, 8 and zero both rules give the true order... and
    // are therefore not listed at all. A real coincidence needs both to be wrong the
    // same way: -1, 2, 5, 8 by magnitude is 0, 1, 2, 5, 8 and from the bottom also.
    let mut v = synthetic();
    v["families"][0]["primary"] = json!(false);
    v["families"][0]["params"]["xs"]["values"] = json!([[-1, 2, 5, 8]]);
    v["families"][0]["ladder"]["examples"][1]["params"] = json!({"xs": [-1, 2, 5, 8]});
    let p = parse(&v);
    let t = by_list(&p, "signed-order.order", "xs", &[-1, 2, 5, 8]);
    let both = seq(&["zero", "v-1", "v2", "v5", "v8"]);
    assert_eq!(t.rule_tags(&both), ["ignores-sign", "counts-from-bottom"]);
    let mut s = begin(&p, t, Mode::Guided);
    assert!(!submit(&mut s, "e1", both));
    assert_eq!(
        s.attempts()[0].misconception,
        None,
        "neither is singled out"
    );
}

/// E-20: what a set tells apart, with and without the zero mark.
#[test]
fn the_zero_mark_makes_every_set_tell_the_rules_apart() {
    let mut v = synthetic();
    v["hypotheses"] = json!([
        {"tag": "left-means-negative", "skill": "angle-sign", "contrast_prompt": "Compare.",
         "rule": {"name": "measure", "of": "sine_left_negative"}},
        {"tag": "distance-unsigned", "skill": "angle-sign", "contrast_prompt": "Compare.",
         "rule": {"name": "abs"}},
        {"tag": "height-from-bottom", "skill": "angle-sign", "contrast_prompt": "Compare.",
         "rule": {"name": "offset", "by": 1}}
    ]);
    let sets = json!([[15, 35, 235, 255], [25, 45, 115, 190], [65, 155, 220, 350]]);

    // Without the zero mark, as a diagnostic form.
    let mut plain = v.clone();
    plain["families"][2]["primary"] = json!(false);
    plain["families"][2]["answer"]
        .as_object_mut()
        .unwrap()
        .remove("separator");
    plain["families"][2]["params"]["angles"]["values"] = sets.clone();
    let p = parse(&plain);
    let tags = |p: &Pack, set: &[i64]| -> Vec<String> {
        by_list(p, "angle-sign.order", "angles", set)
            .instance()
            .unwrap()
            .distinguishes()
            .map(str::to_owned)
            .collect()
    };
    // The first set agrees with "left means negative", the second with "distance
    // without a sign"; the order never shows where the learner puts zero.
    assert_eq!(tags(&p, &[15, 35, 235, 255]), ["distance-unsigned"]);
    assert_eq!(tags(&p, &[25, 45, 115, 190]), ["left-means-negative"]);
    assert_eq!(
        tags(&p, &[65, 155, 220, 350]),
        ["left-means-negative", "distance-unsigned"]
    );

    // With the zero mark and an angle of quadrant II or IV every rule differs.
    let mut marked = v.clone();
    marked["families"][2]["primary"] = json!(false);
    marked["families"][2]["params"]["angles"]["values"] = sets.clone();
    let p = parse(&marked);
    let all = [
        "left-means-negative",
        "distance-unsigned",
        "height-from-bottom",
    ];
    assert_eq!(tags(&p, &[25, 45, 115, 190]), all);
    assert_eq!(tags(&p, &[65, 155, 220, 350]), all);
    // Quadrants I and III only: "left means negative" still agrees with the key.
    assert_eq!(
        tags(&p, &[15, 35, 235, 255]),
        ["distance-unsigned", "height-from-bottom"]
    );

    // So the primary form refuses that set.
    let mut primary = v.clone();
    primary["families"][2]["params"]["angles"]["values"] = sets;
    assert_eq!(
        problems(&primary),
        [(
            "instance_not_distinguishing".to_owned(),
            "/families/2/params".to_owned()
        )]
    );
}

/// An instance whose answer is not defined is refused when the pack is checked.
#[test]
fn an_undefined_instance_is_refused() {
    let undefined = |v: &Value, family: usize| {
        let found = problems(v);
        assert!(
            found.contains(&(
                "instance_undefined".into(),
                format!("/families/{family}/params")
            )),
            "{found:?}"
        );
    };
    // Two equal heights: 30° and 150°.
    let mut v = synthetic();
    v["families"][2]["params"]["angles"]["values"][0] = json!([30, 150, 220, 350]);
    undefined(&v, 2);
    // A height equal to the zero mark.
    let mut v = synthetic();
    v["families"][2]["params"]["angles"]["values"][0] = json!([65, 180, 220, 350]);
    undefined(&v, 2);
    // A derived angle outside its domain, and arguments in the wrong order.
    let mut v = synthetic();
    v["families"][3]["params"]["ref"]["values"] = json!([20, 90]);
    undefined(&v, 3);
    let mut v = synthetic();
    v["families"][3]["derive"]["angle"]["args"] = json!(["quadrant", "ref"]);
    undefined(&v, 3);
    // A zero without an option for it.
    let mut v = synthetic();
    v["families"][1]["answer"]["signs"]
        .as_object_mut()
        .unwrap()
        .remove("zero");
    undefined(&v, 1);
    // A separator with the key of an item.
    let mut v = synthetic();
    v["families"][0]["answer"]["separator"]["key"] = json!("v3");
    undefined(&v, 0);
}

// ------------------------------------------------------------------ sessions and grades

/// ARC-01: a session on an instance is saved, restored and verified; a snapshot with a
/// changed instance is refused.
#[test]
fn a_session_on_an_instance_is_saved_restored_and_verified() {
    let p = pack();
    let t = sine_order(&p);
    let mut s = begin(&p, t, Mode::Guided);
    assert_eq!(s.task_id(), &t.id);
    assert!(!submit(
        &mut s,
        "e1",
        seq(&["zero", "v220", "v350", "v155", "v65"])
    ));
    let snapshot = serde_json::to_value(&s).unwrap();
    let mut back: Session = serde_json::from_value(snapshot.clone()).expect("restorable");
    assert_eq!(back, s);
    back.verify_against(&p).expect("belongs to the pack");
    assert!(submit(&mut back, "e2", t.answer.solution()));
    assert_eq!(back.evidence(), Evidence::Eliminated);

    // The same instance of a pack whose family was edited: the session is not accepted.
    let mut v = synthetic();
    v["families"][2]["hint"] = json!("Another hint.");
    let edited = parse(&v);
    assert!(matches!(
        back.verify_against(&edited),
        Err(SessionError::InvalidSnapshot { .. })
    ));
    // A forged answer key inside the snapshot contradicts the stored verdicts.
    let mut forged = snapshot.clone();
    forged["task"]["answer"]["order"] = json!(["zero", "v220", "v350", "v155", "v65"]);
    assert!(serde_json::from_value::<Session>(forged).is_err());
    // A forged text reads, but the session no longer matches the pack.
    let mut forged = snapshot;
    forged["task"]["prompt"] = json!("Another prompt.");
    let forged: Session = serde_json::from_value(forged).expect("well formed");
    assert!(forged.verify_against(&p).is_err());
    // An instance of no family.
    assert!(matches!(
        Session::begin(
            SessionId::new("s-2").unwrap(),
            &p,
            &TaskId::new("angle-sign.order.0123456789ab").unwrap(),
            Mode::Guided,
            1
        ),
        Err(SessionError::UnknownTask { .. })
    ));
}

/// E-12: the primary form. Only the first submission is graded; with 120 orders one
/// correct first submission is strong evidence.
#[test]
fn the_primary_form_is_graded_by_its_first_submission() {
    let p = pack();
    let t = sine_order(&p);
    assert_eq!(t.answer.guess_space(), Some(120));
    assert!(t.instance().unwrap().primary);

    // Correct at once.
    let mut s = begin(&p, t, Mode::Guided);
    assert!(submit(&mut s, "e1", t.answer.solution()));
    assert_eq!(s.evidence(), Evidence::FirstTry);
    assert_eq!(Grade::from_session(&s), Some(Grade::FirstTry));
    // The same submission delivered again is not a second one.
    assert!(submit(&mut s, "e1", t.answer.solution()));
    assert_eq!(s.attempts().len(), 1);
    assert_eq!(Grade::from_session(&s), Some(Grade::FirstTry));

    // Wrong, then correct on the same instance: a correction, no grade of success.
    let mut s = begin(&p, t, Mode::Guided);
    assert!(!submit(
        &mut s,
        "e1",
        seq(&["v350", "v220", "zero", "v155", "v65"])
    ));
    assert!(submit(&mut s, "e2", t.answer.solution()));
    assert_eq!(s.evidence(), Evidence::Eliminated);
    assert_eq!(Grade::from_session(&s), Some(Grade::NotYet));

    // A fresh instance, correct at once.
    let fresh = by_list(&p, "angle-sign.order", "angles", &[20, 110, 215, 320]);
    let mut s = begin(&p, fresh, Mode::Guided);
    assert!(submit(&mut s, "e1", fresh.answer.solution()));
    assert_eq!(Grade::from_session(&s), Some(Grade::FirstTry));

    // The bound is a parameter: with a stricter one the same success is weak.
    let strict = Params {
        strong_guess_space: 121,
        ..Params::PILOT
    };
    assert_eq!(
        Grade::from_session_with(&s, &strict),
        Some(Grade::WeakFirstTry)
    );

    // A sequence of five items in a pack of schema 2 stays weak: only a primary form
    // of a skill gives strong evidence by picking.
    let fixed = p
        .resolve(&TaskId::new("reserve-thermometer").unwrap())
        .unwrap();
    let mut s = begin(&p, fixed, Mode::Guided);
    assert!(submit(&mut s, "e1", fixed.answer.solution()));
    assert_eq!(Grade::from_session(&s), Some(Grade::WeakFirstTry));
}

/// E-11: the diagnostic form `reduce`. Its guess space is 2 (the reference angle
/// follows from prerequisites), so a correct first answer is weak, and it is not the
/// primary form.
#[test]
fn the_diagnostic_form_gives_weak_evidence_and_part_results() {
    let p = pack();
    let t = p
        .instances_of("angle-sign.reduce")
        .find(|t| t.prompt.contains("sin 220°"))
        .expect("ref 40, quadrant 3");
    assert!(!t.instance().unwrap().primary);
    assert_eq!(t.answer.guess_space(), Some(2));
    let answer = |sign: &str, reference: i64| Answer::Composite {
        parts: BTreeMap::from([
            ("sign".to_owned(), Answer::Key { key: sign.into() }),
            ("reference".to_owned(), Answer::Integer { value: reference }),
        ]),
    };
    assert_eq!(t.answer.solution(), answer("minus", 40));
    // Each part is judged on its own; the verdict names none.
    let results = |a: &Answer| t.answer.part_results(a).unwrap();
    assert_eq!(
        results(&answer("plus", 40)),
        [("sign".to_owned(), false), ("reference".to_owned(), true)]
    );
    assert_eq!(
        results(&answer("minus", 50)),
        [("sign".to_owned(), true), ("reference".to_owned(), false)]
    );
    let verdict = t.answer.check(&answer("plus", 40)).unwrap();
    assert!(!verdict.correct);
    assert_eq!(verdict.feedback, atlas_core::answer::Feedback::WrongValue);
    // A missing, an extra or a mistyped part is not gradable.
    for bad in [
        Answer::Composite {
            parts: BTreeMap::from([(
                "sign".to_owned(),
                Answer::Key {
                    key: "minus".into(),
                },
            )]),
        },
        Answer::Composite {
            parts: BTreeMap::from([
                (
                    "sign".to_owned(),
                    Answer::Key {
                        key: "minus".into(),
                    },
                ),
                ("angle".to_owned(), Answer::Integer { value: 40 }),
            ]),
        },
        Answer::Composite {
            parts: BTreeMap::from([
                ("sign".to_owned(), Answer::Integer { value: 1 }),
                ("reference".to_owned(), Answer::Integer { value: 40 }),
            ]),
        },
        Answer::Integer { value: 40 },
    ] {
        assert!(t.answer.check(&bad).is_err(), "{bad:?}");
    }

    let mut s = begin(&p, t, Mode::Guided);
    assert!(submit(&mut s, "e1", answer("minus", 40)));
    assert_eq!(Grade::from_session(&s), Some(Grade::WeakFirstTry));
    // The sign flipped and then corrected is elimination, not an independent success.
    let mut s = begin(&p, t, Mode::Guided);
    assert!(!submit(&mut s, "e1", answer("plus", 40)));
    assert!(submit(&mut s, "e2", answer("minus", 40)));
    assert_eq!(Grade::from_session(&s), Some(Grade::NotYet));

    // The wire form of a composite answer round-trips; a nested composite is refused.
    let wire = serde_json::to_value(answer("minus", 40)).unwrap();
    assert_eq!(
        wire,
        json!({"kind": "composite", "parts": {
            "reference": {"kind": "integer", "value": 40},
            "sign": {"kind": "choice", "key": "minus"}}})
    );
    assert_eq!(
        serde_json::from_value::<Answer>(wire).unwrap(),
        answer("minus", 40)
    );
    for bad in [
        json!({"kind": "composite"}),
        json!({"kind": "composite", "parts": {"a": {"kind": "composite", "parts": {}}}}),
        json!({"kind": "composite", "parts": {"a b": {"kind": "integer", "value": 1}}}),
        json!({"kind": "composite", "parts": {}, "value": 1}),
        json!({"kind": "integer", "value": 1, "parts": {}}),
    ] {
        assert!(
            serde_json::from_value::<Answer>(bad.clone()).is_err(),
            "{bad}"
        );
    }
    // The input of a composite answer lists its parts and no key.
    let InputSpec::Composite { parts } = t.answer.input(3) else {
        panic!("composite input");
    };
    assert_eq!(parts.len(), 2);
    assert!(!serde_json::to_string(&parts).unwrap().contains("correct"));
}

/// The ladder of an instance comes from its family: an authored focus, the principle,
/// an example on other data, and the steps of the solution of this very instance.
#[test]
fn an_instance_carries_its_own_ladder() {
    let p = pack();
    let t = by_list(&p, "signed-order.order", "xs", &[-7, -2, 3, 9]);
    // The example that works through these very numbers is never the one shown here.
    let example = &t.meta.ladder.examples;
    assert_eq!(example.len(), 1);
    assert!(
        example[0].text.starts_with("Take 4, "),
        "{}",
        example[0].text
    );
    // Other instances draw from both candidates, by their identifier alone.
    let texts: BTreeSet<&str> = p
        .instances_of("signed-order.order")
        .map(|t| t.meta.ladder.examples[0].text.as_str())
        .collect();
    assert_eq!(texts.len(), 2);
    assert_eq!(
        t.meta.ladder.steps,
        [
            "Below zero: \u{2212}7, \u{2212}2. Above zero: 3, 9.",
            "From lowest to highest: \u{2212}7, \u{2212}2, 0, 3, 9."
        ]
    );
    assert_eq!(
        t.prompt,
        "Arrange the numbers \u{2212}7, \u{2212}2, 3, 9 and zero from lowest to highest."
    );

    let mut s = begin(&p, t, Mode::Guided);
    let now = UtcMillis(10);
    let focus = s.hint(ev("h1"), now, false).unwrap();
    assert_eq!(
        focus.content,
        HintContent::Focus {
            param: None,
            text: Some("First decide which of the numbers are below zero.".into())
        }
    );
    assert!(matches!(
        s.hint(ev("h2"), now, false).unwrap().content,
        HintContent::Text { .. }
    ));
    assert!(matches!(
        s.hint(ev("h3"), now, false).unwrap().content,
        HintContent::Example { text } if text.starts_with("Take 4, ")
    ));
    // No lower level names the answer or a side of it.
    for h in s.hints() {
        let shown = serde_json::to_string(&h).unwrap();
        assert!(!shown.contains("\u{2212}7, \u{2212}2, 0"), "{shown}");
    }
    s.offer_solution(false).unwrap();
    let solution = s.confirm_solution(ev("h4"), now, false).unwrap();
    assert!(matches!(
        solution.content,
        HintContent::Answer { steps, .. } if steps.len() == 2
    ));

    // A family without an example for an instance has no Example level there, and the
    // solution does not take its place.
    let reduce = p
        .instances_of("angle-sign.reduce")
        .find(|t| t.prompt.contains("sin 200°"))
        .unwrap();
    let texts: Vec<&str> = reduce
        .meta
        .ladder
        .examples
        .iter()
        .map(|e| e.text.as_str())
        .collect();
    assert_eq!(texts.len(), 1);
    assert!(
        texts[0].starts_with("sin 110°"),
        "the other example, not its own"
    );
    let mut v = synthetic();
    v["families"][3]["ladder"]["examples"] = json!([{ "text": "sin 200°: below, so \u{2212}sin 20°.",
        "params": {"ref": 20, "quadrant": 3} }]);
    let p = parse(&v);
    let own = p
        .instances_of("angle-sign.reduce")
        .find(|t| t.prompt.contains("sin 200°"))
        .unwrap();
    assert!(own.meta.ladder.examples.is_empty());
    let mut s = begin(&p, own, Mode::Guided);
    // The family has no focus: the first level is the principle, then nothing below
    // the solution is left.
    assert!(matches!(
        s.hint(ev("h1"), now, false).unwrap().content,
        HintContent::Text { .. }
    ));
    assert!(matches!(
        s.hint(ev("h2"), now, false),
        Err(SessionError::SolutionNeedsConfirmation)
    ));
}

// ------------------------------------------------------------------ variants and picking

/// E-21: one structure, other numbers; the order on the screen plays no part.
#[test]
fn the_structure_key_is_the_same_for_other_numbers() {
    let p = pack();
    let key = |set: &[i64]| {
        by_list(&p, "angle-sign.order", "angles", set)
            .instance()
            .unwrap()
            .variant_key
            .clone()
    };
    assert_eq!(key(&[65, 155, 220, 350]), key(&[66, 154, 221, 349]));
    assert_eq!(key(&[65, 155, 220, 350]), "4231");
    assert_ne!(key(&[65, 155, 220, 350]), key(&[20, 110, 215, 320]));
    let t = sine_order(&p);
    assert_ne!(
        t.answer.input(1),
        t.answer.input(2),
        "seeds shuffle the display"
    );
    // The number family: signs by rank of magnitude.
    let numbers = |set: &[i64]| {
        by_list(&p, "signed-order.order", "xs", set)
            .instance()
            .unwrap()
            .variant_key
            .clone()
    };
    assert_eq!(numbers(&[-6, -4, -1, 8]), numbers(&[-4, -3, -2, 6]));
    assert_eq!(numbers(&[-6, -4, -1, 8]), "nnnp");
    assert_ne!(numbers(&[-7, -2, 3, 9]), numbers(&[-8, -1, 4, 6]));
}

/// E-22: structures the learner has not seen are kept for delayed checks.
#[test]
fn unseen_structures_are_kept_for_delayed_checks() {
    let p = pack();
    let family = "signed-order.order";
    let all: Vec<&Task> = p.instances_of(family).collect();
    let key = |t: &Task| t.instance().unwrap().variant_key.clone();
    let keys: BTreeSet<String> = all.iter().map(|t| key(t)).collect();
    assert_eq!((all.len(), keys.len()), (8, 6), "8 instances, 6 structures");

    let held = 4;
    let none_ids = BTreeSet::new();
    let none_keys = BTreeSet::new();
    // Nothing seen, six structures, four held: the lesson may take a new one.
    let first = p
        .pick_instance(
            family,
            Seen {
                instances: &none_ids,
                keys: &none_keys,
            },
            Purpose::Lesson,
            held,
        )
        .unwrap();

    // The learner has seen -6, -4, -1, 8 (structure "nnnp") and one more structure:
    // exactly `held` unseen structures are left.
    let shown = by_list(&p, family, "xs", &[-6, -4, -1, 8]);
    let twin = by_list(&p, family, "xs", &[-4, -3, -2, 6]);
    let mut seen_ids: BTreeSet<TaskId> = [shown.id.clone(), first.id.clone()].into();
    let seen_keys: BTreeSet<String> = [key(shown), "npnp".to_owned()].into();
    assert_eq!(keys.difference(&seen_keys).count(), held);
    let seen = Seen {
        instances: &seen_ids,
        keys: &seen_keys,
    };
    // The lesson gets the familiar structure with other numbers...
    let lesson = p
        .pick_instance(family, seen, Purpose::Lesson, held)
        .unwrap();
    assert!(seen_keys.contains(&key(lesson)) && !seen_ids.contains(&lesson.id));
    // ...and a delayed check gets a structure the learner has not seen.
    let delayed = p
        .pick_instance(family, seen, Purpose::Delayed, held)
        .unwrap();
    assert!(!seen_keys.contains(&key(delayed)));
    // Only when no familiar structure has an unseen instance does the lesson dip into
    // the held ones.
    seen_ids.extend(
        all.iter()
            .filter(|t| seen_keys.contains(&key(t)))
            .map(|t| t.id.clone()),
    );
    assert!(seen_ids.contains(&twin.id));
    let seen = Seen {
        instances: &seen_ids,
        keys: &seen_keys,
    };
    let dip = p
        .pick_instance(family, seen, Purpose::Lesson, held)
        .unwrap();
    assert!(!seen_keys.contains(&key(dip)));
    // With one more structure free than held, the lesson takes a new one at once.
    let one_key: BTreeSet<String> = [key(shown)].into();
    let one_id: BTreeSet<TaskId> = [shown.id.clone()].into();
    let early = p
        .pick_instance(
            family,
            Seen {
                instances: &one_id,
                keys: &one_key,
            },
            Purpose::Lesson,
            held,
        )
        .unwrap();
    assert!(!one_key.contains(&key(early)));

    // Picking is deterministic.
    let empty_ids = BTreeSet::new();
    let empty_keys = BTreeSet::new();
    let fresh = Seen {
        instances: &empty_ids,
        keys: &empty_keys,
    };
    assert_eq!(
        p.pick_instance(family, fresh, Purpose::Lesson, held)
            .map(|t| &t.id),
        pack()
            .pick_instance(family, fresh, Purpose::Lesson, held)
            .map(|t| &t.id)
    );

    // Everything seen: no instance for the lesson, and never a "new variant".
    let every_id: BTreeSet<TaskId> = all.iter().map(|t| t.id.clone()).collect();
    let done = Seen {
        instances: &every_id,
        keys: &keys,
    };
    assert!(
        p.pick_instance(family, done, Purpose::Lesson, held)
            .is_none()
    );
    assert!(
        p.pick_instance(family, done, Purpose::Delayed, held)
            .is_none()
    );
    // Every structure seen but an instance left: a familiar structure is not offered
    // as a new variant.
    let one_left: BTreeSet<TaskId> = all[1..].iter().map(|t| t.id.clone()).collect();
    let seen = Seen {
        instances: &one_left,
        keys: &keys,
    };
    assert!(
        p.pick_instance(family, seen, Purpose::Delayed, held)
            .is_none()
    );
    assert_eq!(
        p.pick_instance(family, seen, Purpose::Lesson, held)
            .map(|t| &t.id),
        Some(&all[0].id)
    );
    assert!(
        p.pick_instance("no-such-family", fresh, Purpose::Lesson, held)
            .is_none()
    );
}

/// The case that tells a wrong rule apart is found offline, in a fixed order, among
/// the instances the learner has not seen.
#[test]
fn a_distinguishing_instance_is_found_for_a_hypothesis() {
    let p = pack();
    let none = BTreeSet::new();
    let first = p
        .distinguishing("signed-order", "ignores-sign", &none)
        .unwrap();
    assert!(
        first
            .instance()
            .unwrap()
            .distinguishes()
            .any(|t| t == "ignores-sign")
    );
    assert_eq!(first.meta.skill.as_deref(), Some("signed-order"));
    // The sign form tells "ignores the sign" apart only on a negative number.
    for t in p.instances_of("signed-order.sign") {
        let negative = t.prompt.contains('\u{2212}');
        let tells = t
            .instance()
            .unwrap()
            .distinguishes()
            .any(|t| t == "ignores-sign");
        assert_eq!(tells, negative, "{}", t.prompt);
    }
    let seen: BTreeSet<TaskId> = [first.id.clone()].into();
    let second = p
        .distinguishing("signed-order", "ignores-sign", &seen)
        .unwrap();
    assert_ne!(second.id, first.id);
    // A hypothesis of another skill, one without a model, an unknown one.
    assert!(
        p.distinguishing("signed-order", "left-means-negative", &none)
            .is_none()
    );
    assert!(p.distinguishing("number-line", "by-eye", &none).is_none());
    assert!(p.distinguishing("angle-sign", "nope", &none).is_none());
    assert!(
        p.distinguishing("angle-sign", "left-means-negative", &none)
            .is_some()
    );
}

// ------------------------------------------------------------------ protection

/// A reserve task is in no listing; nothing leads to it.
#[test]
fn reserve_tasks_are_never_listed() {
    let p = pack();
    let summary = serde_json::to_string(&p.summary()).unwrap();
    assert!(!summary.contains("reserve-thermometer") && !summary.contains("Four mornings"));
    assert!(!summary.contains("crane"));
    assert_eq!(p.summary().tasks.len(), 3);
    assert_eq!(p.listed().count(), 3);
    let map = atlas_core::map::knowledge_map(&p, &[]);
    assert!(!serde_json::to_string(&map).unwrap().contains("reserve-"));
    let items = atlas_core::assessment::items_from_pack(&p);
    assert!(items.iter().all(|i| !i.id.as_str().starts_with("reserve-")));
    // The walk through the lesson never reaches one.
    let mut solved = BTreeSet::new();
    let mut at = TaskId::new("compare-two").unwrap();
    for _ in 0..10 {
        solved.insert(at.clone());
        let Some(next) = p.next_task(&at, &solved) else {
            break;
        };
        assert!(!next.as_str().starts_with("reserve-"));
        at = next.clone();
    }

    for (path, value, at) in [
        (
            "/goals",
            json!(["compare-two", "reserve-crane"]),
            "/goals/1",
        ),
        (
            "/tasks/0/requires",
            json!(["reserve-crane"]),
            "/tasks/0/requires/0",
        ),
        (
            "/hypotheses/3/probe",
            json!(["compare-two", "reserve-crane"]),
            "/hypotheses/3/probe/1",
        ),
    ] {
        let mut v = synthetic();
        let (parent, key) = path.rsplit_once('/').unwrap();
        let slot = if parent.is_empty() {
            &mut v
        } else {
            v.pointer_mut(parent).unwrap()
        };
        slot[key] = value;
        assert!(
            problems(&v).contains(&("reserve_referenced".into(), at.into())),
            "{path}: {:?}",
            problems(&v)
        );
    }
    // A family is never a reserve.
    let mut v = synthetic();
    v["families"][1]["role"] = json!("reserve");
    v["families"][1]["context"] = json!("x");
    assert!(problems(&v).contains(&("unknown_name".into(), "/families/1/role".into())));
}

/// A task stored in a session snapshot before schema 3 has no `meta`: it still reads,
/// and writes back without one.
#[test]
fn an_old_task_snapshot_reads_and_writes_unchanged() {
    let old = json!({
        "id": "sine-30", "requires": [], "title": "T", "prompt": "P", "hint": "H",
        "scene": null, "answer": {"kind": "integer", "value": 7},
        "misconceptions": [], "sources": []
    });
    let task: Task = serde_json::from_value(old.clone()).expect("old snapshot reads");
    assert!(task.meta.is_default() && task.instance().is_none());
    assert_eq!(serde_json::to_value(&task).unwrap(), old);
    assert!(task.rule_tags(&Answer::Integer { value: 1 }).is_empty());
}

// ------------------------------------------------------------------ after the review of WP-06b

/// Whether a success is weak is a property of the contract, in a session and in a
/// review alike: the sign of `reduce` is a guess between two whatever is typed beside it.
#[test]
fn a_composite_answer_is_never_stronger_than_its_picked_parts() {
    use atlas_core::schedule::{Fsrs, ReviewKind, review_answer};
    let p = pack();
    let t = p
        .instances_of("angle-sign.reduce")
        .find(|t| t.prompt.contains("sin 220°"))
        .unwrap();
    let key = t.answer.solution();
    let fsrs = Fsrs::default();
    let (_, state) = review_answer(
        &fsrs,
        &p,
        &t.id,
        0,
        ReviewKind::Review,
        &key,
        None,
        UtcMillis(9),
    )
    .expect("graded");
    assert_eq!(state.last_grade, Some(Grade::WeakFirstTry));
    assert!(atlas_core::pack::is_guessable(&t.answer));
    assert!(matches!(
        review_answer(
            &fsrs,
            &p,
            &t.id,
            0,
            ReviewKind::DelayedTransfer,
            &key,
            None,
            UtcMillis(9)
        ),
        Err(atlas_core::schedule::ReviewError::GuessableTransfer)
    ));

    // The typed part no longer marked as given: still a guess between two signs.
    let mut v = synthetic();
    v["families"][3]["answer"]["parts"][1]["given"] = json!(false);
    let p = parse(&v);
    let t = p
        .instances_of("angle-sign.reduce")
        .find(|t| t.prompt.contains("sin 220°"))
        .unwrap();
    assert_eq!(t.answer.guess_space(), Some(2));
    let answer = |sign: &str| Answer::Composite {
        parts: BTreeMap::from([
            ("sign".to_owned(), Answer::Key { key: sign.into() }),
            ("reference".to_owned(), Answer::Integer { value: 40 }),
        ]),
    };
    let mut s = begin(&p, t, Mode::Guided);
    assert!(!submit(&mut s, "e1", answer("plus")));
    assert!(submit(&mut s, "e2", answer("minus")));
    assert_eq!(s.evidence(), Evidence::Eliminated);
    assert_eq!(Grade::from_session(&s), Some(Grade::NotYet));
    let mut s = begin(&p, t, Mode::Guided);
    assert!(submit(&mut s, "e1", answer("minus")));
    assert_eq!(Grade::from_session(&s), Some(Grade::WeakFirstTry));
}

/// The parameter a typed answer reads appears only in the steps of the solution.
#[test]
fn the_answer_parameter_is_not_shown_below_the_solution() {
    for (pointer, at) in [
        ("/families/3/prompt", "/families/3/prompt"),
        ("/families/3/hint", "/families/3/hint"),
        ("/families/3/ladder/focus", "/families/3/ladder/focus"),
        (
            "/families/3/ladder/examples/0/text",
            "/families/3/ladder/examples/0/text",
        ),
    ] {
        let mut v = synthetic();
        let (parent, key) = pointer.rsplit_once('/').unwrap();
        v.pointer_mut(parent).unwrap()[key] = json!("The reference is {ref} degrees.");
        assert!(
            problems(&v).contains(&("template_invalid".into(), at.into())),
            "{pointer}: {:?}",
            problems(&v)
        );
    }
    // The steps may.
    let mut v = synthetic();
    v["families"][3]["ladder"]["solution_steps"][0] = json!("The reference is {ref} degrees.");
    assert!(problems(&v).is_empty());
}

/// What is stored refers to instances by identifier and holds their text: both are
/// pinned here, so a change of the generation is seen before it orphans a record. A
/// change that is meant needs a new revision of every pack with families.
#[test]
fn the_generated_instances_are_pinned() {
    use sha2::{Digest, Sha256};
    let p = pack();
    assert_eq!(sine_order(&p).id.as_str(), "angle-sign.order.8b7288b7a02c");
    let all = serde_json::to_string(p.instances()).unwrap();
    let digest: String = Sha256::digest(all.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(
        digest,
        "14e632ce6187df894beee4585be1a235ef2af5602f04d158d002dfbc0b83e0a9"
    );
}

// ------------------------------------------------------------------ after the final review

/// A formative task is practice: a session on it gives no grade at all.
#[test]
fn a_formative_task_is_never_graded() {
    let p = pack();
    let t = p.resolve(&TaskId::new("compare-far").unwrap()).unwrap();
    let mut s = begin(&p, t, Mode::Guided);
    assert!(s.is_formative());
    // The task is a prediction: its verdict waits for the test on the model.
    let receipt = s
        .submit(
            ev("e1"),
            t.answer.solution(),
            AttemptId::new("a-e1").unwrap(),
            UtcMillis(1_000),
        )
        .unwrap()
        .receipt;
    assert_eq!(receipt.correct, None);
    assert_eq!(Grade::from_session(&s), None);
    assert_eq!(s.observe(ev("o1"), None, UtcMillis(2_000)), Ok(true));
    assert_eq!(s.view().prediction.unwrap().correct, Some(true));
    assert_eq!(Grade::from_session(&s), None);
    assert_eq!(Grade::of_outcome(&s), None);
    // A graded task of the same pack is graded as before.
    let t = p.resolve(&TaskId::new("see-the-line").unwrap()).unwrap();
    let mut s = begin(&p, t, Mode::Guided);
    assert!(submit(&mut s, "e1", t.answer.solution()));
    assert_eq!(Grade::from_session(&s), Some(Grade::FirstTry));
}

/// Limits hold at the boundary, and the instances are counted before any is built.
#[test]
fn limits_are_exact_and_checked_before_building() {
    let sign_family = |id: &str, n: i64| {
        let mut f = synthetic()["families"][1].clone();
        f["id"] = json!(id);
        f["params"]["x"]["values"] = json!((1..=n).collect::<Vec<i64>>());
        f
    };
    // 256 instances in one family are accepted, 257 are not.
    let mut v = synthetic();
    v["families"] = json!([sign_family("a", 256)]);
    assert_eq!(parse(&v).instances().len(), 256);
    v["families"] = json!([sign_family("a", 257)]);
    assert!(!problems(&v).is_empty());
    // 1024 in a pack are accepted, 1025 are not; nothing is built for a refused pack.
    let mut v = synthetic();
    v["families"] = json!([
        sign_family("a", 256),
        sign_family("b", 256),
        sign_family("c", 256),
        sign_family("d", 256)
    ]);
    assert_eq!(parse(&v).instances().len(), 1024);
    v["families"]
        .as_array_mut()
        .unwrap()
        .push(sign_family("e", 1));
    assert_eq!(
        problems(&v),
        [("family_too_large".to_owned(), "/families".to_owned())]
    );
    // A family identifier of 51 bytes is accepted, of 52 refused.
    let mut v = synthetic();
    v["families"] = json!([sign_family(&"f".repeat(51), 2)]);
    assert_eq!(parse(&v).instances()[0].id.as_str().len(), 64);
    v["families"] = json!([sign_family(&"f".repeat(52), 2)]);
    assert!(
        problems(&v)
            .iter()
            .any(|(code, _)| code == "family_id_too_long")
    );
    // A list parameter of 8 numbers is accepted, of 9 refused.
    let mut v = synthetic();
    v["families"][0]["primary"] = json!(false);
    v["families"][0]["params"]["xs"]["values"] = json!([[-8, -6, -4, -2, 1, 3, 5, 7]]);
    v["families"][0]["ladder"]["examples"][1]["params"] =
        json!({"xs": [-8, -6, -4, -2, 1, 3, 5, 7]});
    assert_eq!(parse(&v).instances_of("signed-order.order").count(), 1);
    v["families"][0]["params"]["xs"]["values"] = json!([[-8, -6, -4, -2, 1, 3, 5, 7, 9]]);
    assert!(!problems(&v).is_empty());
    // A prompt that grows past the limit when its values are filled in is refused.
    let mut v = synthetic();
    v["families"][0]["prompt"] = json!(format!("{{xs|{}}}", "{} and ".repeat(120)));
    assert!(
        problems(&v).contains(&("instance_undefined".into(), "/families/0/params".into())),
        "{:?}",
        problems(&v)
    );
}

/// The old identifier a family inherits is a task of an earlier revision: not a task,
/// a family or an instance of this pack.
#[test]
fn a_legacy_identifier_names_nothing_of_this_pack() {
    for (old, code) in [
        ("compare-two".to_owned(), "duplicate_entry"),
        ("signed-order.sign".to_owned(), "duplicate_entry"),
        (
            sine_order(&pack()).id.as_str().to_owned(),
            "instance_collision",
        ),
    ] {
        let mut v = synthetic();
        v["families"][2]["legacy_ids"] = json!([old]);
        assert!(
            problems(&v).contains(&(code.into(), "/families/2/legacy_ids/0".into())),
            "{old}: {:?}",
            problems(&v)
        );
    }
}
