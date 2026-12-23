//! The closed list of named computations a schema 3 pack may refer to: measures (a
//! value of one whole number), oracles over a measure, derived parameters, structure
//! keys and models of a wrong rule.
//!
//! A pack names these; it never describes them. There is no expression language in a
//! pack and nothing here evaluates text. A new subject adds names to this file and
//! nothing else in the family machinery changes: this is the only file of the pack
//! code that knows what a sine is.

use crate::scene::unit_circle::sine_height;
use std::cmp::Ordering;

/// A value of one whole number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    /// The number itself.
    Identity,
    /// Height of the unit-circle point at this many degrees: its sine.
    SineHeight,
    /// A wrong model of the sine height: the side decides the sign, so the value is
    /// the sign of the cosine times the distance from the horizontal axis.
    SineLeftNegative,
}

impl Measure {
    /// Every measure, in name order.
    pub const ALL: [Measure; 3] = [
        Measure::Identity,
        Measure::SineHeight,
        Measure::SineLeftNegative,
    ];

    /// The name a pack uses.
    pub fn name(self) -> &'static str {
        match self {
            Measure::Identity => "identity",
            Measure::SineHeight => "sine_height",
            Measure::SineLeftNegative => "sine_left_negative",
        }
    }

    /// The measure with this name.
    pub fn named(name: &str) -> Option<Measure> {
        Measure::ALL.into_iter().find(|m| m.name() == name)
    }

    /// The value at `x`. Exact where the sine is exact (multiples of 90°), and equal
    /// for angles with the same reference angle, so ties are found by `==`.
    pub fn value(self, x: i64) -> f64 {
        let sine = || sine_height(x as f64).unwrap_or(0.0);
        match self {
            Measure::Identity => x as f64,
            Measure::SineHeight => sine(),
            Measure::SineLeftNegative => {
                let r = x.rem_euclid(360);
                let side = match r {
                    90 | 270 => 0.0,
                    r if !(90..=270).contains(&r) => 1.0,
                    _ => -1.0,
                };
                let v = side * sine().abs();
                if v == 0.0 { 0.0 } else { v }
            }
        }
    }
}

/// The model of a wrong rule (a hypothesis): how the learner who follows it would
/// value what the family's measure values. The answer by the rule is computed by the
/// same oracle and compared by the same contract as the correct one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// The magnitude without its sign.
    Abs,
    /// The value counted from another zero: `by` is added.
    Offset {
        /// What is added to every value.
        by: i64,
    },
    /// Another measure in place of the family's.
    Measure {
        /// The measure the rule uses.
        of: Measure,
    },
}

impl Rule {
    /// The value of `x` by this rule, where the family measures with `measure`.
    pub fn value(self, measure: Measure, x: i64) -> f64 {
        match self {
            Rule::Abs => measure.value(x).abs(),
            Rule::Offset { by } => measure.value(x) + by as f64,
            Rule::Measure { of } => of.value(x),
        }
    }
}

/// The value of `x`: by `rule` when there is one, else by `measure`.
pub fn value(measure: Measure, rule: Option<Rule>, x: i64) -> f64 {
    match rule {
        Some(r) => r.value(measure, x),
        None => measure.value(x),
    }
}

/// The positions of `values` from the lowest to the highest value. `None` when two
/// values are equal or one is not a number: the order is then not defined.
pub fn order(values: &[f64]) -> Option<Vec<usize>> {
    let mut at: Vec<usize> = (0..values.len()).collect();
    if values.iter().any(|v| !v.is_finite()) {
        return None;
    }
    at.sort_by(|&a, &b| values[a].partial_cmp(&values[b]).unwrap_or(Ordering::Equal));
    at.windows(2)
        .all(|w| values[w[0]] < values[w[1]])
        .then_some(at)
}

/// The sign of `v`: -1, 0 or 1. `None` when it is not a number.
pub fn sign(v: f64) -> Option<i8> {
    match v.partial_cmp(&0.0)? {
        Ordering::Less => Some(-1),
        Ordering::Equal => Some(0),
        Ordering::Greater => Some(1),
    }
}

/// A value computed for one item of a list parameter, for the per-item steps of a
/// solution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemFn {
    /// How many degrees the angle is from the nearest end of the horizontal axis (its
    /// reference angle): the distance to the nearest multiple of 180.
    AxisDistance,
}

impl ItemFn {
    /// The name a pack uses.
    pub fn name(self) -> &'static str {
        match self {
            ItemFn::AxisDistance => "axis_distance",
        }
    }

    /// The function with this name.
    pub fn named(name: &str) -> Option<ItemFn> {
        (name == "axis_distance").then_some(ItemFn::AxisDistance)
    }

    /// The value for `x`.
    pub fn apply(self, x: i64) -> i64 {
        match self {
            ItemFn::AxisDistance => {
                let r = x.rem_euclid(180);
                r.min(180 - r)
            }
        }
    }
}

/// A parameter computed from others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Derive {
    /// The angle with reference angle `ref` (1 to 89) in quadrant 1 to 4.
    QuadrantAngle,
}

impl Derive {
    /// The name a pack uses.
    pub fn name(self) -> &'static str {
        match self {
            Derive::QuadrantAngle => "quadrant_angle",
        }
    }

    /// The function with this name.
    pub fn named(name: &str) -> Option<Derive> {
        (name == "quadrant_angle").then_some(Derive::QuadrantAngle)
    }

    /// How many whole-number arguments it takes.
    pub fn arity(self) -> usize {
        match self {
            Derive::QuadrantAngle => 2,
        }
    }

    /// The value, or `None` where it is not defined.
    pub fn apply(self, args: &[i64]) -> Option<i64> {
        match (self, args) {
            (Derive::QuadrantAngle, &[reference, quadrant]) if (1..=89).contains(&reference) => {
                match quadrant {
                    1 => Some(reference),
                    2 => Some(180 - reference),
                    3 => Some(180 + reference),
                    4 => Some(360 - reference),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

/// A key of the structure of a solution, computed from a list of whole numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Normalize {
    /// For a set of angles off the axes: the quadrant of each angle, listed by the rank
    /// of its reference angle. Two sets with the same key are solved by the same steps
    /// with other numbers.
    QuadrantRank,
    /// For a set of numbers: the sign of each number, listed by the rank of its
    /// magnitude.
    SignRank,
}

impl Normalize {
    /// The name a pack uses.
    pub fn name(self) -> &'static str {
        match self {
            Normalize::QuadrantRank => "quadrant_rank",
            Normalize::SignRank => "sign_rank",
        }
    }

    /// The normalization with this name.
    pub fn named(name: &str) -> Option<Normalize> {
        [Normalize::QuadrantRank, Normalize::SignRank]
            .into_iter()
            .find(|n| n.name() == name)
    }

    /// The key, or `None` where it is not defined (an angle on an axis, a zero, two
    /// equal ranks).
    pub fn key(self, xs: &[i64]) -> Option<String> {
        let mut ranked: Vec<(i64, char)> = Vec::with_capacity(xs.len());
        for &x in xs {
            ranked.push(match self {
                Normalize::QuadrantRank => {
                    let r = x.rem_euclid(360);
                    if r % 90 == 0 {
                        return None;
                    }
                    let reference = match r {
                        r if r < 90 => r,
                        r if r < 180 => 180 - r,
                        r if r < 270 => r - 180,
                        r => 360 - r,
                    };
                    (reference, char::from(b'1' + (r / 90) as u8))
                }
                Normalize::SignRank => {
                    if x == 0 {
                        return None;
                    }
                    (x.abs(), if x < 0 { 'n' } else { 'p' })
                }
            });
        }
        ranked.sort();
        ranked
            .windows(2)
            .all(|w| w[0].0 < w[1].0)
            .then(|| ranked.iter().map(|(_, c)| *c).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_left_negative_model_is_the_sign_of_the_cosine_times_the_magnitude() {
        let m = Measure::SineLeftNegative;
        for a in (0..720).step_by(5) {
            let rad = (a as f64).to_radians();
            let want = if a % 180 == 90 {
                0.0
            } else {
                rad.cos().signum() * rad.sin().abs()
            };
            assert!((m.value(a) - want).abs() < 1e-12, "angle {a}");
        }
        // Equal reference angles are equal exactly, so a tie is found by `==`.
        assert_eq!(m.value(150), -Measure::SineHeight.value(30));
        assert_eq!(
            Measure::SineHeight.value(155),
            Measure::SineHeight.value(25)
        );
    }

    #[test]
    fn an_order_with_a_tie_is_not_defined() {
        assert_eq!(order(&[0.5, -1.0, 0.0]), Some(vec![1, 2, 0]));
        assert_eq!(order(&[0.5, 0.5]), None);
        assert_eq!(order(&[f64::NAN, 1.0]), None);
    }

    #[test]
    fn the_quadrant_rank_key_ignores_the_numbers_that_do_not_change_the_steps() {
        let k = Normalize::QuadrantRank;
        assert_eq!(k.key(&[65, 155, 220, 350]).as_deref(), Some("4231"));
        assert_eq!(k.key(&[349, 66, 221, 154]), k.key(&[65, 155, 220, 350]));
        assert_eq!(k.key(&[90, 10, 200, 300]), None);
        assert_eq!(k.key(&[40, 140, 200, 300]), None);
        assert_eq!(Derive::QuadrantAngle.apply(&[40, 3]), Some(220));
        assert_eq!(Derive::QuadrantAngle.apply(&[90, 3]), None);
        assert_eq!(
            Normalize::SignRank.key(&[-7, 3, 9, -2]).as_deref(),
            Some("npnp")
        );
    }
}
