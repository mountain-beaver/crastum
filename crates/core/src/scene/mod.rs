//! Scene mathematics: parameter domains, validated scene states and sample tables for the
//! seven built-in topics, plus the solids lab geometry.
//!
//! Every scene is described by a short vector of integers in "pack units" (the unit the
//! slider moves in). The pack vector of the vertex form, for example, is `[a2, h, k]` and
//! means `y = (a2 / 2)(x − h)² + k`. Integers keep answers exact: two answers are compared
//! as integers, never as floating-point screen values.

pub mod solid;
pub mod unit_circle;
pub mod vertex_form;
pub mod view;

use serde::{Deserialize, Serialize};
use std::fmt;
use thiserror::Error;

/// The kind of interactive model a task uses. Serialized in `snake_case`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SceneKind {
    /// Point on the unit circle at an angle; its height is the sine. `[angle_deg]`.
    UnitCircle,
    /// Parabola in vertex form `y = (a2/2)(x − h)² + k`. `[a2, h, k]`.
    VertexForm,
    /// Line `y = (m2/2)·x + b` with a half-integer slope. `[m2, b]`.
    Line,
    /// Harmonic motion: displacement as a fraction of the amplitude at a phase. `[phase_deg]`.
    Harmonic,
    /// Ohm's law with a fixed 4 Ω resistor: `I = U / 4`. `[volts]`.
    Ohm,
    /// Binary search: items left after halving 64 items `n` times, `64 / 2ⁿ`. `[steps]`.
    Halving,
    /// Powers of two: combinations of `n` bits, `2ⁿ`. `[bits]`.
    PowersOfTwo,
}

impl SceneKind {
    /// All kinds, in the order of the built-in topics.
    pub const ALL: [SceneKind; 7] = [
        SceneKind::UnitCircle,
        SceneKind::VertexForm,
        SceneKind::Line,
        SceneKind::Harmonic,
        SceneKind::Ohm,
        SceneKind::Halving,
        SceneKind::PowersOfTwo,
    ];

    /// The wire name (`vertex_form`, ...).
    pub fn name(self) -> &'static str {
        match self {
            SceneKind::UnitCircle => "unit_circle",
            SceneKind::VertexForm => "vertex_form",
            SceneKind::Line => "line",
            SceneKind::Harmonic => "harmonic",
            SceneKind::Ohm => "ohm",
            SceneKind::Halving => "halving",
            SceneKind::PowersOfTwo => "powers_of_two",
        }
    }

    /// Looks a kind up by its wire name.
    pub fn from_name(name: &str) -> Option<SceneKind> {
        SceneKind::ALL.into_iter().find(|k| k.name() == name)
    }

    /// The spacing of the landmark values of the first parameter, where the model has
    /// them: on the unit circle every 15 degrees (30, 45, 60, 90 and their mirror
    /// images). A pointer may settle on a landmark; a typed value is taken as it is.
    pub fn landmark_step(self) -> Option<i32> {
        match self {
            SceneKind::UnitCircle => Some(15),
            _ => None,
        }
    }

    /// Parameter domains, in vector order.
    pub fn params(self) -> &'static [ParamSpec] {
        const ANGLE: ParamSpec = ParamSpec {
            name: "angle_deg",
            min: 0,
            max: 360,
        };
        match self {
            SceneKind::UnitCircle => &[ANGLE],
            SceneKind::VertexForm => &[
                ParamSpec {
                    name: "a2",
                    min: -6,
                    max: 6,
                },
                ParamSpec {
                    name: "h",
                    min: -3,
                    max: 3,
                },
                ParamSpec {
                    name: "k",
                    min: -3,
                    max: 3,
                },
            ],
            SceneKind::Line => &[
                ParamSpec {
                    name: "m2",
                    min: -6,
                    max: 6,
                },
                ParamSpec {
                    name: "b",
                    min: -3,
                    max: 3,
                },
            ],
            SceneKind::Harmonic => &[ParamSpec {
                name: "phase_deg",
                min: 0,
                max: 360,
            }],
            SceneKind::Ohm => &[ParamSpec {
                name: "volts",
                min: 0,
                max: 16,
            }],
            SceneKind::Halving => &[ParamSpec {
                name: "steps",
                min: 0,
                max: 6,
            }],
            SceneKind::PowersOfTwo => &[ParamSpec {
                name: "bits",
                min: 0,
                max: 6,
            }],
        }
    }
}

impl fmt::Display for SceneKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Inclusive integer domain of one scene parameter, in pack units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ParamSpec {
    /// Parameter name, used in feedback and validation messages.
    pub name: &'static str,
    /// Smallest allowed value.
    pub min: i32,
    /// Largest allowed value.
    pub max: i32,
}

/// Why a parameter vector is not a valid scene state.
#[derive(Debug, Clone, PartialEq, Error, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum SceneError {
    /// The vector has the wrong number of values for the scene.
    #[error("{kind} takes {expected} values, got {found}")]
    WrongArity {
        /// Scene kind.
        kind: SceneKind,
        /// Required number of values.
        expected: usize,
        /// Supplied number of values.
        found: usize,
    },
    /// A value is NaN, infinite or has a fractional part.
    #[error("{param} must be a whole number, got {value}")]
    NotInteger {
        /// Parameter name.
        param: &'static str,
        /// The supplied value.
        value: f64,
    },
    /// A value lies outside the parameter domain.
    #[error("{param} = {value} is outside {min}..={max}")]
    OutOfBounds {
        /// Parameter name.
        param: &'static str,
        /// The supplied value.
        value: f64,
        /// Smallest allowed value.
        min: i32,
        /// Largest allowed value.
        max: i32,
    },
}

/// A validated scene: a kind and one in-domain integer per parameter.
///
/// Constructed only through [`SceneState::new`] or [`SceneState::from_f64`], so every
/// value is inside its [`ParamSpec`]. Serialized as `{"kind": "...", "values": [...]}`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "RawScene", into = "RawScene")]
pub struct SceneState {
    kind: SceneKind,
    values: Vec<i32>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawScene {
    kind: SceneKind,
    values: Vec<i64>,
}

impl TryFrom<RawScene> for SceneState {
    type Error = SceneError;
    fn try_from(raw: RawScene) -> Result<Self, SceneError> {
        let values: Vec<f64> = raw.values.iter().map(|&v| v as f64).collect();
        SceneState::from_f64(raw.kind, &values)
    }
}

impl From<SceneState> for RawScene {
    fn from(s: SceneState) -> RawScene {
        RawScene {
            kind: s.kind,
            values: s.values.into_iter().map(i64::from).collect(),
        }
    }
}

impl SceneState {
    /// Validates integer values against the domains of `kind`.
    pub fn new(kind: SceneKind, values: &[i32]) -> Result<SceneState, SceneError> {
        let as_f64: Vec<f64> = values.iter().map(|&v| f64::from(v)).collect();
        SceneState::from_f64(kind, &as_f64)
    }

    /// Validates values that arrived as JSON numbers: each must be a finite whole number
    /// inside its domain. Reports the first offending parameter.
    pub fn from_f64(kind: SceneKind, values: &[f64]) -> Result<SceneState, SceneError> {
        let specs = kind.params();
        if values.len() != specs.len() {
            return Err(SceneError::WrongArity {
                kind,
                expected: specs.len(),
                found: values.len(),
            });
        }
        let mut out = Vec::with_capacity(values.len());
        for (spec, &value) in specs.iter().zip(values) {
            if !value.is_finite() || value.fract() != 0.0 {
                return Err(SceneError::NotInteger {
                    param: spec.name,
                    value,
                });
            }
            if value < f64::from(spec.min) || value > f64::from(spec.max) {
                return Err(SceneError::OutOfBounds {
                    param: spec.name,
                    value,
                    min: spec.min,
                    max: spec.max,
                });
            }
            // In range of i32 because the domain is.
            out.push(value as i32);
        }
        Ok(SceneState { kind, values: out })
    }

    /// The scene kind.
    pub fn kind(&self) -> SceneKind {
        self.kind
    }

    /// The parameter values in pack units.
    pub fn values(&self) -> &[i32] {
        &self.values
    }

    /// Whether two states show the same mathematical object. Angles 0° and 360° are the
    /// same point; every other parameter must match exactly.
    pub fn equivalent(&self, other: &SceneState) -> bool {
        if self.kind != other.kind {
            return false;
        }
        match self.kind {
            SceneKind::UnitCircle | SceneKind::Harmonic => {
                self.values[0].rem_euclid(360) == other.values[0].rem_euclid(360)
            }
            _ => self.values == other.values,
        }
    }

    /// Name of the first parameter whose value differs from `other`, ignoring
    /// equivalences. `None` when the states are equivalent or of different kinds.
    pub fn first_difference(&self, other: &SceneState) -> Option<&'static str> {
        if self.kind != other.kind || self.equivalent(other) {
            return None;
        }
        self.kind
            .params()
            .iter()
            .zip(self.values.iter().zip(&other.values))
            .find(|(_, (a, b))| a != b)
            .map(|(spec, _)| spec.name)
    }

    /// The model's output value for this state: sine height, parabola vertex height,
    /// line intercept, displacement, current in amperes, items left or combinations.
    pub fn readout(&self) -> f64 {
        let v = &self.values;
        match self.kind {
            // Domain is 0..=360, so the angle is finite and evaluation cannot fail.
            SceneKind::UnitCircle | SceneKind::Harmonic => {
                unit_circle::sine_height(f64::from(v[0])).unwrap_or(0.0)
            }
            SceneKind::VertexForm => f64::from(v[2]),
            SceneKind::Line => f64::from(v[1]),
            SceneKind::Ohm => f64::from(v[0]) / 4.0,
            SceneKind::Halving => 64.0 / f64::from(1u32 << v[0]),
            SceneKind::PowersOfTwo => f64::from(1u32 << v[0]),
        }
    }

    /// The model's output at an arbitrary `input` for this state, used to recompute a
    /// pack's table rows: the sine of `input` degrees (unit circle, harmonic), `y(input)`
    /// (vertex form, line), the current at `input` volts (Ohm), items left after `input`
    /// halvings of 64 or combinations of `input` bits (whole numbers 0..=30 only).
    /// `None` for a non-finite input or one outside those whole-number ranges.
    pub fn output_at(&self, input: f64) -> Option<f64> {
        if !input.is_finite() {
            return None;
        }
        let v = &self.values;
        let count =
            || (input.fract() == 0.0 && (0.0..=30.0).contains(&input)).then_some(input as u32);
        match self.kind {
            SceneKind::UnitCircle | SceneKind::Harmonic => unit_circle::sine_height(input).ok(),
            SceneKind::VertexForm => Some(vertex_form::y(v[0], v[1], v[2], input)),
            SceneKind::Line => Some(f64::from(v[0]) / 2.0 * input + f64::from(v[1])),
            SceneKind::Ohm => Some(input / 4.0),
            SceneKind::Halving => count().map(|n| 64.0 / f64::from(1u32 << n)),
            SceneKind::PowersOfTwo => count().map(|n| f64::from(1u32 << n)),
        }
    }

    /// A sample table computed independently of any plot viewport: `(input, output)` rows
    /// at fixed inputs for the scene, as shown in the accessible data table.
    pub fn table(&self) -> Vec<(f64, f64)> {
        let v = &self.values;
        match self.kind {
            SceneKind::UnitCircle | SceneKind::Harmonic => [
                0, 30, 45, 60, 90, 120, 150, 180, 210, 240, 270, 300, 330, 360,
            ]
            .into_iter()
            .map(|a| {
                let a = f64::from(a);
                (a, unit_circle::sine_height(a).unwrap_or(0.0))
            })
            .collect(),
            SceneKind::VertexForm => (-3..=3)
                .map(|x| {
                    let x = f64::from(x);
                    (x, vertex_form::y(v[0], v[1], v[2], x))
                })
                .collect(),
            SceneKind::Line => (-3..=3)
                .map(|x| {
                    let x = f64::from(x);
                    (x, f64::from(v[0]) / 2.0 * x + f64::from(v[1]))
                })
                .collect(),
            SceneKind::Ohm => [0, 4, 8, 12, 16]
                .into_iter()
                .map(|u| (f64::from(u), f64::from(u) / 4.0))
                .collect(),
            SceneKind::Halving => (0..=6)
                .map(|n| (f64::from(n), 64.0 / f64::from(1u32 << n)))
                .collect(),
            SceneKind::PowersOfTwo => (0..=6)
                .map(|n| (f64::from(n), f64::from(1u32 << n)))
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for k in SceneKind::ALL {
            assert_eq!(SceneKind::from_name(k.name()), Some(k));
            let json = serde_json::to_string(&k).expect("ser");
            assert_eq!(json, format!("\"{}\"", k.name()));
        }
        assert_eq!(SceneKind::from_name("vertex"), None);
    }

    #[test]
    fn validation() {
        assert!(SceneState::new(SceneKind::VertexForm, &[2, 2, -1]).is_ok());
        assert_eq!(
            SceneState::new(SceneKind::VertexForm, &[2, 2]),
            Err(SceneError::WrongArity {
                kind: SceneKind::VertexForm,
                expected: 3,
                found: 2
            })
        );
        assert!(matches!(
            SceneState::new(SceneKind::VertexForm, &[7, 0, 0]),
            Err(SceneError::OutOfBounds { param: "a2", .. })
        ));
        assert!(matches!(
            SceneState::from_f64(SceneKind::Line, &[0.5, 0.0]),
            Err(SceneError::NotInteger { param: "m2", .. })
        ));
        assert!(matches!(
            SceneState::from_f64(SceneKind::Ohm, &[f64::NAN]),
            Err(SceneError::NotInteger { .. })
        ));
        assert!(
            SceneState::new(SceneKind::Line, &[0, 0]).is_ok(),
            "zero slope is valid"
        );
    }

    #[test]
    fn readouts_and_tables_use_exact_anchors() {
        let s = |k, v: &[i32]| SceneState::new(k, v).expect("valid");
        assert_eq!(s(SceneKind::UnitCircle, &[90]).readout(), 1.0);
        assert_eq!(s(SceneKind::Harmonic, &[180]).readout(), 0.0);
        assert_eq!(s(SceneKind::Ohm, &[12]).readout(), 3.0);
        assert_eq!(s(SceneKind::Halving, &[6]).readout(), 1.0);
        assert_eq!(s(SceneKind::PowersOfTwo, &[5]).readout(), 32.0);
        let wave = s(SceneKind::UnitCircle, &[55]).table();
        assert!(wave.contains(&(270.0, -1.0)) && wave.contains(&(360.0, 0.0)));
        let line = s(SceneKind::Line, &[-4, 0]).table();
        assert!(line.contains(&(2.0, -4.0)), "y = -2x at x = 2");
    }

    #[test]
    fn outputs_at_arbitrary_inputs_match_the_tables() {
        for kind in SceneKind::ALL {
            let values: Vec<i32> = kind.params().iter().map(|p| p.max.min(2)).collect();
            let state = SceneState::new(kind, &values).expect("valid");
            for (input, output) in state.table() {
                assert_eq!(state.output_at(input), Some(output), "{kind} at {input}");
            }
            assert_eq!(state.output_at(f64::NAN), None);
        }
        let p = SceneState::new(SceneKind::PowersOfTwo, &[0]).expect("valid");
        assert_eq!(p.output_at(10.0), Some(1024.0));
        assert_eq!(p.output_at(2.5), None);
        assert_eq!(p.output_at(31.0), None);
        let ohm = SceneState::new(SceneKind::Ohm, &[0]).expect("valid");
        assert_eq!(ohm.output_at(9.0), Some(2.25));
    }

    #[test]
    fn angles_wrap_for_equivalence() {
        let a = SceneState::new(SceneKind::UnitCircle, &[0]).expect("valid");
        let b = SceneState::new(SceneKind::UnitCircle, &[360]).expect("valid");
        assert!(a.equivalent(&b));
        assert_eq!(a.first_difference(&b), None);
        let p = SceneState::new(SceneKind::VertexForm, &[2, 2, -1]).expect("valid");
        let q = SceneState::new(SceneKind::VertexForm, &[2, 0, -1]).expect("valid");
        assert_eq!(p.first_difference(&q), Some("h"));
    }

    #[test]
    fn serde_rejects_out_of_domain() {
        let ok: SceneState =
            serde_json::from_str(r#"{"kind":"vertex_form","values":[2,2,-1]}"#).expect("valid");
        assert_eq!(ok.values(), &[2, 2, -1]);
        assert!(
            serde_json::from_str::<SceneState>(r#"{"kind":"vertex_form","values":[9,2,-1]}"#)
                .is_err()
        );
        assert!(
            serde_json::from_str::<SceneState>(r#"{"kind":"cone","values":[1]}"#).is_err(),
            "unknown kind"
        );
    }
}
