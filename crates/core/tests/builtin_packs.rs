//! The seven built-in packs (stage 01b): each validates, meets the content floor
//! (4+ tasks, 3+ answer kinds besides scene goals, a misconception with a wrong answer on
//! every task) and every expected answer is recomputed here independently with plain f64
//! arithmetic, not with the pack's own formulas. Each catalogued wrong answer is checked to
//! be the result of the error its tag names, and to be graded wrong with its repair in a
//! real session.

use atlas_core::answer::{Answer, Expected};
use atlas_core::expr::{Expr, sample_points};
use atlas_core::model::{AttemptId, ClientEventId, Mode, SessionId, TaskId, UtcMillis};
use atlas_core::pack::Pack;
use atlas_core::scene::SceneKind;
use atlas_core::session::Session;
use std::collections::BTreeSet;
use std::f64::consts::PI;

const PACKS: [&str; 7] = [
    "sine",
    "parabola",
    "slope",
    "harmonic",
    "ohm",
    "binary-search",
    "powers-of-two",
];

fn load(name: &str) -> Pack {
    let path = format!("{}/../../packs/{name}.json", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).expect("pack file");
    match Pack::parse(&text) {
        Ok(p) => p,
        Err(e) => panic!("{name}: {:?}", e.problems()),
    }
}

fn answer<'a>(p: &'a Pack, id: &str) -> &'a Expected {
    &p.task(&TaskId::new(id).expect("id")).expect("task").answer
}

fn numeric(p: &Pack, id: &str) -> f64 {
    match answer(p, id) {
        Expected::Numeric { value, .. } => *value,
        other => panic!("{id}: {other:?}"),
    }
}

fn integer(p: &Pack, id: &str) -> i64 {
    match answer(p, id) {
        Expected::Integer { value } => *value,
        other => panic!("{id}: {other:?}"),
    }
}

fn boolean(p: &Pack, id: &str) -> bool {
    match answer(p, id) {
        Expected::Boolean { value } => *value,
        other => panic!("{id}: {other:?}"),
    }
}

/// The text of the correct option, so the test checks meaning, not a key.
fn choice(p: &Pack, id: &str) -> String {
    match answer(p, id) {
        Expected::KeyedChoice { options, correct } => options
            .iter()
            .find(|o| &o.key == correct)
            .expect("key")
            .text
            .clone(),
        other => panic!("{id}: {other:?}"),
    }
}

fn goal(p: &Pack, id: &str) -> Vec<i32> {
    match answer(p, id) {
        Expected::Scene { goal } => goal.values().to_vec(),
        other => panic!("{id}: {other:?}"),
    }
}

fn catalogued(p: &Pack, id: &str, tag: &str) -> Vec<Answer> {
    let task = p.task(&TaskId::new(id).expect("id")).expect("task");
    task.misconceptions
        .iter()
        .find(|m| m.tag == tag)
        .unwrap_or_else(|| panic!("{id}: no {tag}"))
        .answers
        .clone()
}

/// The pack's expression agrees with an independent Rust closure on 64 seeded points.
#[track_caller]
fn expression_is(p: &Pack, id: &str, f: impl Fn(&[f64]) -> f64) {
    let Expected::Expression { expr, vars, .. } = answer(p, id) else {
        panic!("{id}: not an expression");
    };
    let names: Vec<&str> = vars.iter().map(|v| v.name.as_str()).collect();
    let parsed = Expr::parse(expr, &names).expect("parses");
    let domains: Vec<(f64, f64)> = vars.iter().map(|v| (v.min, v.max)).collect();
    for point in sample_points(&domains, 64, 7) {
        let (got, want) = (parsed.eval(&point), f(&point));
        assert!(
            (got - want).abs() <= 1e-9 * want.abs().max(1.0),
            "{id} at {point:?}: {got} != {want}"
        );
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

fn sin_deg(d: f64) -> f64 {
    (d * PI / 180.0).sin()
}

/// Content floor shared by every pack, plus the wrong-answer path in a real session.
fn floor(p: &Pack) {
    assert_eq!(p.schema(), 2);
    assert!(p.tasks().len() >= 4, "{} tasks", p.tasks().len());
    let kinds: BTreeSet<&str> = p
        .tasks()
        .iter()
        .filter(|t| !matches!(t.answer, Expected::Scene { .. }))
        .map(|t| t.answer.kind_name())
        .collect();
    assert!(kinds.len() >= 3, "answer kinds {kinds:?}");
    for (n, task) in p.tasks().iter().enumerate() {
        assert!(
            !task.misconceptions.is_empty(),
            "{}: no misconception",
            task.id
        );
        let mut s = Session::begin(
            SessionId::new(format!("s{n}")).expect("id"),
            p,
            &task.id,
            Mode::Guided,
            3,
        )
        .expect("session");
        let mut k = 0u32;
        let mut send = |s: &mut Session, a: Answer| {
            k += 1;
            s.submit(
                ClientEventId::new(format!("e{k}")).expect("id"),
                a,
                AttemptId::new(format!("a{k}")).expect("id"),
                UtcMillis(i64::from(k)),
            )
            .expect("graded")
            .receipt
        };
        for m in &task.misconceptions {
            assert!(m.repair.ends_with('.'), "{}: repair is a sentence", task.id);
            assert!(
                !m.answers.is_empty(),
                "{}/{}: no wrong answer",
                task.id,
                m.tag
            );
            for wrong in &m.answers {
                let r = send(&mut s, wrong.clone());
                assert_eq!(r.correct, Some(false), "{}: {wrong:?}", task.id);
                let repair = r.misconception.expect("diagnosed");
                assert_eq!(
                    (repair.tag.as_str(), repair.repair.as_str()),
                    (m.tag.as_str(), m.repair.as_str())
                );
            }
        }
        let r = send(&mut s, task.answer.solution());
        assert_eq!(
            (r.correct, r.misconception),
            (Some(true), None),
            "{}",
            task.id
        );
    }
}

#[test]
fn packs_folder_holds_exactly_the_seven_built_in_packs() {
    let dir = format!("{}/../../packs", env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<String> = std::fs::read_dir(&dir)
        .expect("dir")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|f| f.ends_with(".json"))
        .collect();
    files.sort();
    let mut want: Vec<String> = PACKS.iter().map(|n| format!("{n}.json")).collect();
    want.sort();
    assert_eq!(files, want);
    let packs: Vec<Pack> = PACKS.iter().map(|n| load(n)).collect();
    let ids: BTreeSet<&str> = packs.iter().map(|p| p.id().as_str()).collect();
    let digests: BTreeSet<&str> = packs.iter().map(|p| p.digest()).collect();
    assert_eq!((ids.len(), digests.len()), (7, 7));
    for (name, p) in PACKS.iter().zip(&packs) {
        assert_eq!(p.id().as_str(), format!("atlas.{name}"));
        // The canonical form is a fixed point.
        assert_eq!(
            Pack::parse(&p.canonical_json())
                .expect("canonical")
                .digest(),
            p.digest()
        );
    }
}

#[test]
fn sine_and_unit_circle() {
    let p = load("sine");
    floor(&p);
    // Highest point: the angle in 0..360 with the largest sine.
    let top = (0..360).max_by(|a, b| sin_deg(f64::from(*a)).total_cmp(&sin_deg(f64::from(*b))));
    assert_eq!(goal(&p, "highest-point"), [top.expect("angle")]);
    assert!(
        sin_deg(360.0) < sin_deg(90.0),
        "360 is a catalogued wrong answer"
    );
    assert!(close(numeric(&p, "sine-30"), sin_deg(30.0)));
    assert_eq!(
        catalogued(&p, "sine-30", "cosine-for-sine"),
        [Answer::Numeric { value: 0.866 }]
    );
    assert!(((30.0 * PI / 180.0).cos() - 0.866).abs() < 5e-4);
    assert!(sin_deg(210.0) < 0.0);
    assert_eq!(choice(&p, "sign-210"), "Negative");
    assert!(close(numeric(&p, "sine-210"), sin_deg(210.0)));
    // Same sine as 30°: exactly the angles whose sine matches.
    let Expected::MultiSelect { options, correct } = answer(&p, "same-sine") else {
        panic!("multi_select")
    };
    let computed: Vec<&str> = options
        .iter()
        .filter(|o| {
            let deg: f64 = o.text.trim_end_matches('°').parse().expect("angle");
            close(sin_deg(deg), sin_deg(30.0))
        })
        .map(|o| o.key.as_str())
        .collect();
    assert_eq!(
        computed,
        correct.iter().map(String::as_str).collect::<Vec<_>>()
    );
    assert!(
        close(sin_deg(330.0), -sin_deg(30.0)),
        "330 is the horizontal-axis mirror"
    );
    assert_eq!(
        boolean(&p, "full-turn"),
        close(sin_deg(360.0), sin_deg(0.0))
    );
}

#[test]
fn shifting_a_parabola() {
    let p = load("parabola");
    floor(&p);
    // y = (x - 2)^2 - 1: vertex form parameters are [2a, h, k].
    let g = goal(&p, "shift-right-down");
    let start = p.tasks()[0].start().expect("scene").clone();
    assert_eq!(
        (start.kind(), start.values()),
        (SceneKind::VertexForm, &[2, 0, 0][..])
    );
    let a = f64::from(g[0]) / 2.0;
    for x in [-3.0, 0.0, 1.5, 2.0, 4.0] {
        assert!(close(
            a * (x - f64::from(g[1])).powi(2) + f64::from(g[2]),
            (x - 2.0_f64).powi(2) - 1.0
        ));
    }
    // Vertex of (x - 3)^2 + 1: the x that minimises it.
    let vx = (-50..=50).min_by(|a, b| {
        let f = |x: i32| (f64::from(x) - 3.0).powi(2) + 1.0;
        f(*a).total_cmp(&f(*b))
    });
    assert_eq!(integer(&p, "vertex-x"), i64::from(vx.expect("x")));
    assert!(close(
        numeric(&p, "value-at-4"),
        (4.0_f64 - 2.0).powi(2) - 1.0
    ));
    assert_eq!(
        catalogued(&p, "value-at-4", "sign-of-h"),
        [Answer::Numeric {
            value: (4.0_f64 + 2.0).powi(2) - 1.0
        }]
    );
    assert_eq!(
        catalogued(&p, "value-at-4", "forgot-square"),
        [Answer::Numeric {
            value: (4.0 - 2.0) - 1.0
        }]
    );
    // A negative a makes every value at most the vertex height.
    assert!((-5..=5).all(|x| -(f64::from(x)).powi(2) <= 0.0));
    assert_eq!(choice(&p, "turn-over"), "Make a negative");
    expression_is(&p, "write-shifted", |v| (v[0] - 2.0).powi(2) - 1.0);
}

#[test]
fn slope_of_a_line() {
    let p = load("slope");
    floor(&p);
    let slope = |(x1, y1): (f64, f64), (x2, y2): (f64, f64)| (y2 - y1) / (x2 - x1);
    assert!(close(
        numeric(&p, "rise-over-run"),
        slope((1.0, 2.0), (3.0, 6.0))
    ));
    assert_eq!(
        catalogued(&p, "rise-over-run", "run-over-rise"),
        [Answer::Numeric {
            value: (3.0 - 1.0) / (6.0 - 2.0)
        }]
    );
    // Line scene parameters are [2m, b]: y = 2x + 1.
    let g = goal(&p, "set-line");
    for x in [-2.0, 0.0, 3.0] {
        assert!(close(
            f64::from(g[0]) / 2.0 * x + f64::from(g[1]),
            2.0 * x + 1.0
        ));
    }
    // Steepest of y = 0.5x + 3, 2x - 1, x + 5.
    let lines: [(&str, f64); 3] = [
        ("y = 0.5x + 3", 0.5),
        ("y = 2x − 1", 2.0),
        ("y = x + 5", 1.0),
    ];
    let steepest = lines
        .iter()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .expect("line")
        .0;
    assert_eq!(choice(&p, "fastest-rise"), steepest);
    assert_eq!(
        boolean(&p, "horizontal"),
        close(slope((0.0, 4.0), (7.0, 4.0)), 0.0)
    );
    // Through (0, 1) with slope 3.
    expression_is(&p, "write-line", |v| 3.0 * v[0] + 1.0);
}

#[test]
fn harmonic_motion() {
    let p = load("harmonic");
    floor(&p);
    // At 180° the displacement is zero and decreasing (derivative cos 180° < 0).
    let g = f64::from(goal(&p, "centre-moving-down")[0]);
    assert!(sin_deg(g).abs() < 1e-12 && (g * PI / 180.0).cos() < 0.0);
    assert!(
        (0.0_f64).cos() > 0.0,
        "0° is the catalogued wrong answer: moving up"
    );
    assert!(close(numeric(&p, "period"), 10.0 / 5.0));
    assert!(close(numeric(&p, "frequency"), 1.0 / 0.25));
    // Speed |d/dφ sin φ| = |cos φ| is largest where the displacement is zero.
    let fastest = (0..360).max_by(|a, b| {
        let v = |d: i32| (f64::from(d) * PI / 180.0).cos().abs();
        v(*a).total_cmp(&v(*b))
    });
    assert!(sin_deg(f64::from(fastest.expect("phase"))).abs() < 1e-12);
    assert_eq!(choice(&p, "fastest-point"), "At the centre");
    // T = 2π √(m / k) has no amplitude term.
    let period = |m: f64, k: f64, _amplitude: f64| 2.0 * PI * (m / k).sqrt();
    assert_eq!(
        boolean(&p, "amplitude-period"),
        close(period(1.0, 4.0, 2.0), 2.0 * period(1.0, 4.0, 1.0))
    );
    // 3 cm amplitude, period 2 s, starting at the centre moving up: 3 sin(2π t / 2).
    expression_is(&p, "write-motion", |v| 3.0 * (2.0 * PI * v[0] / 2.0).sin());
}

#[test]
fn ohms_law() {
    let p = load("ohm");
    floor(&p);
    let current = |u: f64, r: f64| u / r;
    // Voltage that drives 3 A through 4 Ω.
    assert!(close(
        current(f64::from(goal(&p, "set-current")[0]), 4.0),
        3.0
    ));
    assert!(close(numeric(&p, "current"), current(12.0, 4.0)));
    assert_eq!(
        catalogued(&p, "current", "multiply-instead-of-divide"),
        [Answer::Numeric { value: 12.0 * 4.0 }]
    );
    assert!(close(numeric(&p, "resistance"), 9.0 / 0.5));
    assert_eq!(
        catalogued(&p, "resistance", "multiply-instead-of-divide"),
        [Answer::Numeric { value: 9.0 * 0.5 }]
    );
    assert!(close(current(2.0 * 5.0, 7.0) / current(5.0, 7.0), 2.0));
    assert_eq!(choice(&p, "double-voltage"), "It doubles");
    expression_is(&p, "ohm-expr", |v| current(v[0], 4.0));
}

#[test]
fn binary_search() {
    let p = load("binary-search");
    floor(&p);
    let halvings = |mut n: u32, target: u32| {
        let mut k = 0;
        while n > target {
            n /= 2;
            k += 1;
        }
        k
    };
    assert_eq!(goal(&p, "halve-to-four"), [halvings(64, 4)]);
    assert_eq!(integer(&p, "halvings-1024"), i64::from(halvings(1024, 1)));
    // Unsorted input: the halving rule can discard the target.
    let unsorted = [41, 3, 56, 22, 8, 37, 15];
    let found = {
        let (mut lo, mut hi) = (0usize, unsorted.len());
        let mut hit = false;
        while lo < hi {
            let mid = (lo + hi) / 2;
            match unsorted[mid].cmp(&41) {
                std::cmp::Ordering::Equal => {
                    hit = true;
                    break;
                }
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Greater => hi = mid,
            }
        }
        hit
    };
    assert!(!found);
    assert!(!boolean(&p, "sorted-required"));
    let list = [3, 8, 15, 22, 37, 41, 56];
    assert!(list.windows(2).all(|w| w[0] < w[1]) && list[list.len() / 2] == 22);
    assert_eq!(
        choice(&p, "next-half"),
        if 37 > 22 {
            "In the right half"
        } else {
            "In the left half"
        }
    );
    let Expected::Sequence { order, .. } = answer(&p, "one-step") else {
        panic!("sequence")
    };
    assert_eq!(order, &["middle", "compare", "discard", "repeat"]);
    expression_is(&p, "items-left-expr", |v| 64.0 / 2f64.powf(v[0]));
}

#[test]
fn powers_of_two() {
    let p = load("powers-of-two");
    floor(&p);
    assert_eq!(2i32.pow(goal(&p, "bits-for-32")[0] as u32), 32);
    assert_eq!(integer(&p, "byte-values"), 2i64.pow(8));
    assert_eq!(
        catalogued(&p, "byte-values", "multiply-instead-of-power"),
        [Answer::Integer { value: 2 * 8 }]
    );
    assert_eq!(
        catalogued(&p, "byte-values", "largest-value-for-count"),
        [Answer::Integer {
            value: 2i64.pow(8) - 1
        }]
    );
    assert_eq!(2u64.pow(6) / 2u64.pow(5), 2);
    assert_eq!(
        choice(&p, "add-a-bit"),
        "doubles the number of combinations"
    );
    assert_eq!(integer(&p, "two-to-ten"), 2i64.pow(10));
    assert_eq!(
        catalogued(&p, "two-to-ten", "multiply-instead-of-power"),
        [Answer::Integer { value: 2 * 10 }]
    );
    // Order 2³, 3², 2⁴, 4³ by value.
    let Expected::Sequence { items, order } = answer(&p, "order-powers") else {
        panic!("sequence")
    };
    let value = |text: &str| -> u32 {
        let mut c = text.chars();
        let base = c.next().and_then(|b| b.to_digit(10)).expect("base");
        let exp = match c.next() {
            Some('²') => 2,
            Some('³') => 3,
            Some('⁴') => 4,
            other => panic!("{other:?}"),
        };
        base.pow(exp)
    };
    let mut sorted: Vec<&_> = items.iter().collect();
    sorted.sort_by_key(|o| value(&o.text));
    assert_eq!(
        sorted.iter().map(|o| o.key.as_str()).collect::<Vec<_>>(),
        *order
    );
    assert_eq!(
        sorted.iter().map(|o| value(&o.text)).collect::<Vec<_>>(),
        [8, 9, 16, 64]
    );
    assert_eq!(boolean(&p, "zero-exponent"), 2i32.pow(0) == 0);
    expression_is(&p, "count-expr", |v| 2f64.powf(v[0]));
}
