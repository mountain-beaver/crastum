//! The draft of the sine lesson in schema 3 (tutor pedagogy WP-12a):
//! `packs/fixtures/sine-v3-draft.json`. The core checks the pack when it reads it; these
//! tests check the content again by their own arithmetic: every instance of the three
//! forms of the core skill, the rules of composition of the primary form, how often a
//! surface strategy would pass, the levels of help below the solution, and the stories.
//! The built-in sine pack is not touched (its digest is pinned in `pack_v3`).

use atlas_core::answer::{Answer, Expected};
use atlas_core::model::{ClientEventId, Mode, SessionId, TaskId, UtcMillis};
use atlas_core::pack::family::{Grading, Interaction, ParamValue, Role};
use atlas_core::pack::{CheckOptions, Pack, Task};
use atlas_core::session::{HintContent, Session, SessionError};
use std::collections::{BTreeMap, BTreeSet};

const DRAFT: &str = include_str!("../../../packs/fixtures/sine-v3-draft.json");
const ORDER: &str = "signed-height.order";
const REDUCE: &str = "signed-height.reduce";
const SIGN: &str = "signed-height.sign";

fn pack() -> Pack {
    Pack::parse_with(DRAFT, &CheckOptions::AUTHORED)
        .unwrap_or_else(|e| panic!("{:?}", e.problems()))
}

fn height(angle: i64) -> f64 {
    (angle as f64).to_radians().sin()
}

/// Distance of the angle from the horizontal line, in degrees.
fn reference(angle: i64) -> i64 {
    let r = angle.rem_euclid(180);
    if r <= 90 { r } else { 180 - r }
}

fn quadrant(angle: i64) -> i64 {
    angle.rem_euclid(360) / 90 + 1
}

fn list(t: &Task, name: &str) -> Vec<i64> {
    match &t.instance().expect("instance").params[name] {
        ParamValue::List(xs) => xs.clone(),
        ParamValue::Int(x) => vec![*x],
    }
}

fn order_of(t: &Task) -> Vec<String> {
    match &t.answer {
        Expected::Sequence { order, .. } => order.clone(),
        other => panic!("not an ordering: {other:?}"),
    }
}

/// The texts of the items of an ordering, in the order of the key.
fn key_texts(t: &Task) -> Vec<String> {
    let Expected::Sequence { items, order } = &t.answer else {
        panic!("not an ordering");
    };
    order
        .iter()
        .map(|k| {
            items
                .iter()
                .find(|i| &i.key == k)
                .expect("item")
                .text
                .clone()
        })
        .collect()
}

/// The key of an ordering computed here: the angles by their sine, with zero between.
fn own_key(angles: &[i64]) -> Vec<String> {
    let mut items: Vec<(f64, String)> = angles
        .iter()
        .map(|a| (height(*a), format!("sin {a}°")))
        .collect();
    items.push((0.0, "0 (centre line)".to_owned()));
    items.sort_by(|a, b| a.0.total_cmp(&b.0));
    items.into_iter().map(|(_, text)| text).collect()
}

fn ev(s: &str) -> ClientEventId {
    ClientEventId::new(s).expect("id")
}

fn begin(p: &Pack, t: &Task) -> Session {
    Session::begin(SessionId::new("s").unwrap(), p, &t.id, Mode::Guided, 3).expect("session")
}

/// The texts of the levels below the solution, as a session gives them.
fn lower_levels(p: &Pack, t: &Task) -> Vec<String> {
    let mut s = begin(p, t);
    let mut out = Vec::new();
    for i in 0..4 {
        match s.hint(ev(&format!("h{i}")), UtcMillis(1), false) {
            Ok(grant) => match grant.content {
                HintContent::Focus { text, .. } => out.push(text.expect("an authored focus")),
                HintContent::Text { text } | HintContent::Example { text } => out.push(text),
                other => panic!("{}: a solution without a confirmation: {other:?}", t.id),
            },
            Err(SessionError::SolutionNeedsConfirmation) => return out,
            // A prediction takes no help before it is fixed: its ladder is not reached.
            Err(SessionError::HintsUnavailable { .. })
                if t.meta.interaction == atlas_core::pack::family::Interaction::Predict =>
            {
                return out;
            }
            Err(e) => panic!("{}: {e:?}", t.id),
        }
    }
    panic!("{}: more than three levels below the solution", t.id);
}

#[test]
fn the_draft_is_a_valid_authored_pack_and_nothing_else_reads_it() {
    let p = pack();
    assert!(Pack::parse(DRAFT).is_err(), "not readable by a host path");
    assert!(!DRAFT.contains('\u{2014}'));
    assert_eq!(p.instances_of(ORDER).count(), 48);
    assert_eq!(p.instances_of(REDUCE).count(), 45);
    assert_eq!(p.instances_of(SIGN).count(), 24);
    let skills: Vec<&str> = p.skills().iter().map(|s| s.id.as_str()).collect();
    assert_eq!(
        skills,
        [
            "locate-angle",
            "height-grows",
            "read-height",
            "exact-values",
            "signed-height",
            "same-height",
            "full-turn"
        ]
    );
    let tags: Vec<&str> = p.hypotheses().iter().map(|h| h.tag.as_str()).collect();
    assert_eq!(
        tags,
        [
            "left-means-negative",
            "distance-unsigned",
            "height-from-bottom"
        ]
    );
    // What the lesson must contain (LESSONS-AND-SKILLS 4.1).
    let of = |f: &dyn Fn(&Task) -> bool| p.tasks().iter().filter(|t| f(t)).count();
    assert!(
        of(&|t| t.meta.grading == Grading::Formative && t.id.as_str().starts_with("probe-")) >= 5
    );
    assert_eq!(
        of(&|t| t.meta.interaction == Interaction::Predict && t.meta.grading == Grading::Formative),
        2
    );
    assert_eq!(
        of(&|t| t.meta.interaction == Interaction::Predict && t.meta.grading == Grading::Graded),
        3
    );
    assert_eq!(of(&|t| t.meta.role == Role::Application), 2);
    assert_eq!(of(&|t| t.meta.role == Role::Reserve), 1);
    // The primary form of the core skill is the ordering, and only it.
    for t in p.instances() {
        let i = t.instance().unwrap();
        assert_eq!(i.primary, i.family == ORDER);
        assert_eq!(t.meta.skill.as_deref(), Some("signed-height"));
        assert!(
            t.meta.open.is_empty(),
            "the model is closed until the answer"
        );
    }
}

#[test]
fn every_instance_of_the_primary_form_follows_the_rules_of_composition() {
    let p = pack();
    let mut keys = BTreeSet::new();
    let mut sets = BTreeSet::new();
    let mut below_counts = BTreeMap::new();
    let mut quadrants = [0usize; 4];
    for t in p.instances_of(ORDER) {
        let angles = list(t, "angles");
        assert_eq!(angles.len(), 4);
        let mut refs: Vec<i64> = angles.iter().map(|a| reference(*a)).collect();
        refs.sort_unstable();
        assert!(
            angles.iter().all(|a| (1..360).contains(a) && a % 90 != 0),
            "{angles:?}"
        );
        assert!(refs.windows(2).all(|w| w[1] - w[0] >= 15), "{angles:?}");
        let below = angles.iter().filter(|a| **a > 180).count();
        assert!((1..=3).contains(&below), "{angles:?}");
        assert!(
            angles.iter().any(|a| [2, 4].contains(&quadrant(*a))),
            "{angles:?}"
        );
        *below_counts.entry(below).or_insert(0usize) += 1;
        for a in &angles {
            quadrants[(quadrant(*a) - 1) as usize] += 1;
        }

        // The key, by this file's own arithmetic; the heights are far apart.
        assert_eq!(key_texts(t), own_key(&angles), "{angles:?}");
        let mut hs: Vec<f64> = angles.iter().map(|a| height(*a)).chain([0.0]).collect();
        hs.sort_by(f64::total_cmp);
        assert!(hs.windows(2).all(|w| w[1] - w[0] > 0.03), "{angles:?}");
        assert_eq!(t.answer.guess_space(), Some(120));
        assert!(t.answer.check(&t.answer.solution()).unwrap().correct);

        // The prompt names the five things to order and never their order.
        let key = key_texts(t).join(", ");
        assert!(!t.prompt.contains(&key));
        for a in &angles {
            assert!(t.prompt.contains(&format!("sin {a}°")));
        }

        // Each of the three wrong rules gives another answer, computed here as well.
        let i = t.instance().unwrap();
        assert_eq!(
            i.distinguishes().collect::<Vec<_>>(),
            [
                "left-means-negative",
                "distance-unsigned",
                "height-from-bottom"
            ]
        );
        let by_rule = |f: &dyn Fn(i64) -> f64, zero: f64| -> Vec<String> {
            let mut items: Vec<(f64, String)> =
                angles.iter().map(|a| (f(*a), format!("v{a}"))).collect();
            items.push((zero, "zero".to_owned()));
            items.sort_by(|a, b| a.0.total_cmp(&b.0));
            items.into_iter().map(|(_, k)| k).collect()
        };
        let left = by_rule(
            &|a| (a as f64).to_radians().cos().signum() * height(a).abs(),
            0.0,
        );
        let unsigned = by_rule(&|a| height(a).abs(), 0.0);
        let bottom = by_rule(&|a| 1.0 + height(a), 0.0);
        for (tag, own) in [
            ("left-means-negative", left),
            ("distance-unsigned", unsigned),
            ("height-from-bottom", bottom),
        ] {
            let rule = i.rules.iter().find(|r| r.tag == tag).unwrap();
            assert_eq!(
                rule.answer,
                Answer::Sequence { keys: own.clone() },
                "{angles:?} {tag}"
            );
            assert_ne!(own, order_of(t), "{angles:?} {tag}");
        }

        assert!(
            keys.insert(i.variant_key.clone()),
            "one structure per set: {angles:?}"
        );
        let mut sorted = angles.clone();
        sorted.sort_unstable();
        assert!(sets.insert(sorted));
    }
    assert!(keys.len() >= 20 && p.instances_of(ORDER).count() >= 40);
    // One, two and three points below the line, equally often; the prompt does not say.
    assert_eq!(below_counts, BTreeMap::from([(1, 16), (2, 16), (3, 16)]));
    assert!(
        quadrants.iter().all(|q| (40..=56).contains(q)),
        "{quadrants:?}"
    );
}

/// A learner who skips the idea and applies a surface rule must not pass more often
/// than a blind choice among the orders the rule leaves open.
#[test]
fn surface_strategies_do_not_pass_the_primary_form() {
    let p = pack();
    let all: Vec<(Vec<i64>, Vec<String>)> = p
        .instances_of(ORDER)
        .map(|t| (list(t, "angles"), key_texts(t)))
        .collect();
    let n = all.len() as f64;
    let rate = |f: &dyn Fn(&[i64]) -> Vec<String>| -> f64 {
        all.iter().filter(|(a, key)| &f(a) == key).count() as f64 / n
    };
    let text = |a: i64| format!("sin {a}°");
    let zero = || "0 (centre line)".to_owned();
    let side = |a: &[i64], below: bool, key: &dyn Fn(i64) -> i64, descending: bool| {
        let mut xs: Vec<i64> = a.iter().copied().filter(|x| (*x > 180) == below).collect();
        xs.sort_by_key(|x| key(*x));
        if descending {
            xs.reverse();
        }
        xs.into_iter().map(text).collect::<Vec<_>>()
    };
    let joined = |below: Vec<String>, above: Vec<String>| -> Vec<String> {
        below.into_iter().chain([zero()]).chain(above).collect()
    };
    // Knows the sides, then sorts each side by the size of the angle, in any of the four
    // combinations of directions. A blind order inside the sides would pass 0.19 of the
    // sets (1/4 with two and two, 1/6 with three on one side).
    for below_desc in [false, true] {
        for above_desc in [false, true] {
            let r = rate(&|a| {
                joined(
                    side(a, true, &|x| x, below_desc),
                    side(a, false, &|x| x, above_desc),
                )
            });
            assert!(
                r <= 0.25,
                "sides, then angle size ({below_desc}, {above_desc}): {r}"
            );
        }
    }
    // Sorts everything by the size of the angle, with zero at any fixed place.
    for at in 0..5 {
        for descending in [false, true] {
            let r = rate(&|a| {
                let mut xs = a.to_vec();
                xs.sort_unstable();
                if descending {
                    xs.reverse();
                }
                let mut out: Vec<String> = xs.into_iter().map(text).collect();
                out.insert(at, zero());
                out
            });
            assert!(r <= 0.09, "angle order, zero at {at}: {r}");
        }
    }
    // Keeps the order of the sentence, or reads it backwards.
    let as_listed = all
        .iter()
        .filter(|(a, key)| {
            let listed: Vec<String> = a.iter().map(|x| text(*x)).collect();
            let without: Vec<String> = key
                .iter()
                .filter(|k| !k.starts_with('0'))
                .cloned()
                .collect();
            let reversed: Vec<String> = without.iter().rev().cloned().collect();
            listed == without || listed == reversed
        })
        .count();
    assert_eq!(as_listed, 0);
    // No place in the sentence is the usual place of the lowest or the highest height.
    for i in 0..4 {
        let lowest = all.iter().filter(|(a, key)| key[0] == text(a[i])).count() as f64 / n;
        let highest = all.iter().filter(|(a, key)| key[4] == text(a[i])).count() as f64 / n;
        assert!(
            lowest <= 0.32 && highest <= 0.32,
            "place {i}: {lowest} {highest}"
        );
    }
    // Zero has no usual place.
    for at in 1..=3 {
        let share = all
            .iter()
            .filter(|(_, key)| key[at].starts_with('0'))
            .count() as f64
            / n;
        assert!((share - 1.0 / 3.0).abs() < 0.01);
    }
    // What the form cannot tell, measured and recorded (LESSONS-AND-SKILLS 4.0, D-94): a
    // learner with the sides right who uses "further from the line is higher" on both
    // sides passes exactly the sets with one point below, where the lower side has
    // nothing to order. The rule of the lower side is tested by the other two thirds.
    let one_direction = rate(&|a| {
        joined(
            side(a, true, &reference, false),
            side(a, false, &reference, false),
        )
    });
    assert!((one_direction - 1.0 / 3.0).abs() < 0.01, "{one_direction}");
}

#[test]
fn every_instance_of_the_diagnostic_forms_is_right() {
    let p = pack();
    // reduce: reference angles 10 to 80 in steps of 5, quadrants II to IV.
    let mut seen = BTreeSet::new();
    let mut plus = 0;
    for t in p.instances_of(REDUCE) {
        let (r, q) = (list(t, "ref")[0], list(t, "quadrant")[0]);
        assert!((10..=80).contains(&r) && r % 5 == 0 && (2..=4).contains(&q));
        let angle = match q {
            2 => 180 - r,
            3 => 180 + r,
            _ => 360 - r,
        };
        assert!(seen.insert(angle));
        assert_eq!(
            t.prompt,
            format!(
                "Write sin {angle}° using an angle between 0° and 90°: choose the sign and type the angle."
            )
        );
        let sign = if height(angle) > 0.0 { "plus" } else { "minus" };
        plus += usize::from(sign == "plus");
        assert!((height(angle).abs() - height(r)).abs() < 1e-12);
        let own = Answer::Composite {
            parts: BTreeMap::from([
                ("sign".to_owned(), Answer::Key { key: sign.into() }),
                ("reference".to_owned(), Answer::Integer { value: r }),
            ]),
        };
        assert_eq!(t.answer.solution(), own);
        // The angle follows from prerequisites: the sign alone is what can be guessed.
        assert_eq!(t.answer.guess_space(), Some(2));
        assert_eq!(t.meta.role, Role::Practice);
        // "Distance without a sign" answers plus everywhere, "left means negative"
        // answers minus on the left: each is told apart where it is wrong.
        let tags: Vec<&str> = t.instance().unwrap().distinguishes().collect();
        assert_eq!(tags.contains(&"distance-unsigned"), q != 2, "{angle}");
        assert_eq!(tags.contains(&"left-means-negative"), q != 3, "{angle}");
    }
    assert_eq!((seen.len(), plus), (45, 15));

    // sign: every quadrant and every axis.
    let mut by_answer = BTreeMap::new();
    for t in p.instances_of(SIGN) {
        let a = list(t, "angle")[0];
        let h = height(a);
        let own = if a % 180 == 0 {
            "zero"
        } else if h > 0.0 {
            "pos"
        } else {
            "neg"
        };
        assert_eq!(t.answer.solution(), Answer::Key { key: own.into() }, "{a}");
        assert_eq!(t.prompt, format!("Is sin {a}° positive, negative or zero?"));
        *by_answer.entry(own).or_insert(0usize) += 1;
        let tags: Vec<&str> = t.instance().unwrap().distinguishes().collect();
        let off_axis = a % 90 != 0;
        assert_eq!(
            tags.contains(&"left-means-negative"),
            off_axis && [2, 4].contains(&quadrant(a)) || a == 90 || a == 270,
            "{a}: {tags:?}"
        );
        assert_eq!(
            tags.contains(&"distance-unsigned"),
            a > 180,
            "{a}: {tags:?}"
        );
    }
    assert_eq!(
        by_answer,
        BTreeMap::from([("neg", 11), ("pos", 11), ("zero", 2)])
    );
    // Each hypothesis with a model has cases that tell it apart in every form.
    let none = BTreeSet::new();
    for tag in [
        "left-means-negative",
        "distance-unsigned",
        "height-from-bottom",
    ] {
        assert!(
            p.distinguishing("signed-height", tag, &none).is_some(),
            "{tag}"
        );
    }
    for family in [REDUCE, SIGN] {
        for tag in ["left-means-negative", "distance-unsigned"] {
            let n = p
                .instances_of(family)
                .filter(|t| t.instance().unwrap().distinguishes().any(|x| x == tag))
                .count();
            assert!(n >= 10, "{family} {tag}: {n}");
        }
    }
}

/// Every level below the solution leaves the answer to the learner.
#[test]
fn no_level_below_the_solution_gives_the_answer_of_an_instance() {
    let p = pack();
    for t in p.instances() {
        let levels = lower_levels(&p, t);
        assert_eq!(levels.len(), 3, "{}: focus, principle, example", t.id);
        let family = &t.instance().unwrap().family;
        let forbidden: Vec<String> = match family.as_str() {
            ORDER => {
                let key = key_texts(t);
                let at = key.iter().position(|k| k.starts_with('0')).unwrap();
                let mut out = vec![key.join(", ")];
                // A whole side of two or more heights, in order.
                for side in [&key[..at], &key[at + 1..]] {
                    if side.len() > 1 {
                        out.push(side.join(", "));
                    }
                }
                out
            }
            REDUCE => {
                let (r, q) = (list(t, "ref")[0], list(t, "quadrant")[0]);
                let sign = if q == 2 { "+" } else { "\u{2212}" };
                let angle = [0, 0, 180 - r, 180 + r, 360 - r][q as usize];
                vec![format!("{sign} sin {r}°"), format!("sin {angle}°")]
            }
            _ => vec![format!("sin {}°", list(t, "angle")[0])],
        };
        for level in &levels {
            for f in &forbidden {
                assert!(!level.contains(f.as_str()), "{}: {level} / {f}", t.id);
            }
        }
        // The example of an ordering is about three other heights.
        if family == ORDER {
            let angles = list(t, "angles");
            let named = angles
                .iter()
                .filter(|a| levels[2].contains(&format!("sin {a}°")))
                .count();
            assert_eq!(named, 0, "{}: the example reuses the angles", t.id);
        }
        // The solution, after a confirmation, ends with the answer.
        let mut s = begin(&p, t);
        for i in 0..3 {
            s.hint(ev(&format!("h{i}")), UtcMillis(1), false).unwrap();
        }
        s.offer_solution(false).unwrap();
        let HintContent::Answer { steps, answer } = s
            .confirm_solution(ev("c"), UtcMillis(2), false)
            .unwrap()
            .content
        else {
            panic!("an answer");
        };
        assert_eq!(answer, t.answer.solution());
        assert!(
            steps.len() >= 2 && !steps.iter().any(|x| x.contains('{')),
            "{steps:?}"
        );
        if family == ORDER {
            assert!(steps.last().unwrap().contains(&key_texts(t).join(", ")));
        }
    }
    // The examples of one family differ, so a second task does not repeat the first.
    for family in [ORDER, REDUCE, SIGN] {
        let texts: BTreeSet<String> = p
            .instances_of(family)
            .map(|t| t.meta.ladder.examples[0].text.clone())
            .collect();
        assert_eq!(texts.len(), 3, "{family}");
    }
}

/// The fixed tasks: each has its ladder, and no level below the solution contains the
/// text of the correct option, the correct number or the order.
#[test]
fn the_fixed_tasks_have_ladders_that_do_not_give_the_answer() {
    let p = pack();
    for t in p.tasks() {
        if t.meta.role == Role::Reserve {
            assert!(t.meta.ladder.is_empty(), "a check has no help");
            continue;
        }
        let l = &t.meta.ladder;
        assert!(l.focus.is_some() && l.steps.len() >= 2, "{}", t.id);
        let mut lower = vec![l.focus.clone().unwrap()];
        lower.extend(l.examples.iter().map(|e| e.text.clone()));
        let answers: Vec<String> = match &t.answer {
            Expected::KeyedChoice { options, correct } => {
                vec![
                    options
                        .iter()
                        .find(|o| &o.key == correct)
                        .unwrap()
                        .text
                        .clone(),
                ]
            }
            Expected::Sequence { .. } => vec![key_texts(t).join(", ")],
            Expected::Numeric { value, .. } => vec![format!("{value}")],
            Expected::Integer { value } => vec![format!("{value}°")],
            Expected::MultiSelect { options, correct } => vec![
                correct
                    .iter()
                    .map(|k| options.iter().find(|o| &o.key == k).unwrap().text.clone())
                    .collect::<Vec<_>>()
                    .join(" and "),
            ],
            _ => vec![],
        };
        // The principle may list every case of a rule, but then it lists all of them.
        let hint_lists_all = match &t.answer {
            Expected::KeyedChoice { options, .. } => options
                .iter()
                .all(|o| t.hint.to_lowercase().contains(&o.text.to_lowercase())),
            _ => false,
        };
        if !hint_lists_all {
            lower.push(t.hint.clone());
        }
        for text in &lower {
            for a in &answers {
                assert!(
                    !text.to_lowercase().contains(&a.to_lowercase()),
                    "{}: \"{text}\" contains \"{a}\"",
                    t.id
                );
            }
        }
        // A task with a ladder gives its levels in order through a session. A
        // prediction gives none before it is committed: explained first, it would not
        // be a prediction. Its steps come as the explanation after the test.
        if t.meta.interaction == Interaction::Predict {
            let mut s = begin(&p, t);
            assert_eq!(
                s.hint(ev("h"), UtcMillis(1), false),
                Err(SessionError::HintsUnavailable { mode: Mode::Guided }),
                "{}",
                t.id
            );
        } else if t.meta.role != Role::Reserve {
            let levels = lower_levels(&p, t);
            assert_eq!(
                levels.len(),
                2 + usize::from(!l.examples.is_empty()),
                "{}",
                t.id
            );
        }
    }
}

/// The stories: the key by this file's arithmetic, no method named, and the check kept
/// apart from everything a learner trains on.
#[test]
fn the_stories_are_right_and_the_check_is_kept_apart() {
    let p = pack();
    let story = |id: &str, angles: [i64; 4]| -> String {
        let t = p.tasks().iter().find(|t| t.id.as_str() == id).expect(id);
        let Expected::Sequence { items, order } = &t.answer else {
            panic!("an ordering");
        };
        // The item with no angle in its text is the level of the centre.
        let value = |key: &String| -> f64 {
            let text = &items.iter().find(|i| &i.key == key).unwrap().text;
            angles
                .iter()
                .find(|a| text.contains(&format!(" {a}°")))
                .map_or(0.0, |a| height(*a))
        };
        let values: Vec<f64> = order.iter().map(value).collect();
        assert!(values.windows(2).all(|w| w[0] < w[1]), "{id}: {values:?}");
        assert_eq!(values.iter().filter(|v| **v == 0.0).count(), 1);
        assert_eq!(t.answer.guess_space(), Some(120));
        for a in angles {
            assert!(t.prompt.contains(&format!("{a}°")), "{id}");
        }
        let mut refs: Vec<i64> = angles.iter().map(|a| reference(*a)).collect();
        refs.sort_unstable();
        assert!(refs.windows(2).all(|w| w[1] - w[0] >= 15), "{id}");
        assert!(angles.iter().any(|a| [2, 4].contains(&quadrant(*a))));
        // The structure key, as the core computes it for the primary form.
        let mut ranked = angles.to_vec();
        ranked.sort_by_key(|a| reference(*a));
        ranked.iter().map(|a| quadrant(*a).to_string()).collect()
    };
    let wheel = story("apply-wheel", [40, 115, 165, 275]);
    let rope = story("apply-push", [15, 110, 215, 310]);
    let check = story("dev-reserve-high-bar", [50, 165, 215, 290]);
    assert!(wheel != rope && check != wheel && check != rope);

    for t in p
        .tasks()
        .iter()
        .filter(|t| t.meta.role != Role::Lesson && t.meta.role != Role::Practice)
    {
        // The convention for the angle is in the statement; the method is not.
        assert!(t.prompt.contains("counterclockwise"), "{}", t.id);
        let said = format!("{} {}", t.title, t.prompt).to_lowercase();
        for word in [
            "sine",
            "sin ",
            "circle",
            "centre line",
            "negative",
            "positive",
            "trigonometr",
            "half",
        ] {
            assert!(!said.contains(word), "{}: names \"{word}\"", t.id);
        }
    }
    // The check: in no listing, no help, a title that names nothing, and its angles and
    // structure used nowhere else in the pack.
    let reserve = p
        .tasks()
        .iter()
        .find(|t| t.meta.role == Role::Reserve)
        .unwrap();
    assert_eq!(reserve.meta.context.as_deref(), Some("dev-high-bar"));
    assert_eq!(reserve.title, "A new situation");
    assert!(
        !serde_json::to_string(&p.summary())
            .unwrap()
            .contains("high-bar")
    );
    assert!(p.listed().all(|t| t.id != reserve.id));
    let used: BTreeSet<Vec<i64>> = p
        .instances_of(ORDER)
        .map(|t| {
            let mut a = list(t, "angles");
            a.sort_unstable();
            a
        })
        .collect();
    assert!(!used.contains(&vec![50, 165, 215, 290]));
    // The structure of the check and of each story belongs to no instance of the lesson.
    let keys: BTreeSet<&str> = p
        .instances_of(ORDER)
        .map(|t| t.instance().unwrap().variant_key.as_str())
        .collect();
    for key in [&check, &wheel, &rope] {
        assert!(!keys.contains(key.as_str()), "{key}");
    }
    for t in p.tasks().iter().filter(|t| t.id != reserve.id) {
        let text = serde_json::to_string(t).unwrap();
        assert!(
            !text.contains("gymnast") && !text.contains("high bar"),
            "{}",
            t.id
        );
    }
    // The lesson is one path from the exploration to the wave, and the practice forms
    // are not on it: a learner who already knows the idea can start with the primary
    // form at once.
    let lesson: Vec<&Task> = p
        .tasks()
        .iter()
        .filter(|t| t.meta.role == Role::Lesson)
        .collect();
    assert_eq!(lesson.first().unwrap().id.as_str(), "explore-circle");
    assert_eq!(lesson.last().unwrap().id.as_str(), "wave-trace");
    // The full turn is taught before a task that relies on it.
    let at = |id: &str| lesson.iter().position(|t| t.id.as_str() == id).unwrap();
    assert!(at("full-turn-400") < at("same-height-30"));
    // The checks of what the lesson builds on are offered on demand: nothing requires
    // them and they require nothing. The rest is one path.
    let (optional, path): (Vec<&Task>, Vec<&Task>) =
        lesson.iter().copied().partition(|t| t.meta.optional);
    assert_eq!(optional.len(), 6);
    for t in &optional {
        assert!(t.requires.is_empty(), "{}", t.id);
        assert!(t.id.as_str().starts_with("probe-"), "{}", t.id);
        assert_eq!(t.meta.grading, Grading::Formative, "{}", t.id);
    }
    for pair in path.windows(2) {
        assert_eq!(pair[1].requires, [pair[0].id.clone()], "{}", pair[1].id);
    }
    // No wall of text: an explanation is cut into steps by its author, and what is
    // left as the prompt is short.
    for t in &lesson {
        let words = t.prompt.split_whitespace().count();
        assert!(words <= 75, "{}: a prompt of {words} words", t.id);
        for step in &t.meta.intro {
            assert!(step.text.split_whitespace().count() <= 30, "{}", step.text);
            // On a model every step shows a state of it.
            assert!(
                t.start().is_none() || !step.show.is_empty(),
                "{}: a step shows a state",
                t.id
            );
        }
    }
    for id in ["explore-circle", "worked-three"] {
        assert!(p.task(&TaskId::new(id).unwrap()).unwrap().meta.intro.len() >= 6);
    }
    // Every prediction says where it is tested, as data.
    for t in p
        .tasks()
        .iter()
        .filter(|t| t.meta.interaction == Interaction::Predict)
    {
        let target = t.meta.observe.as_ref().expect("a target state");
        assert!(
            !target.equivalent(t.start().expect("a start state")),
            "{}",
            t.id
        );
        assert!(
            t.prompt.contains(&format!("{}°", target.values()[0])),
            "{}",
            t.id
        );
    }
}
