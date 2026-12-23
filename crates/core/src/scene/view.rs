//! What a host may draw of a scene (SCN-1): every number of a scene comes from here.
//! A capability that is closed is absent from the [`Board`], not hidden by the host.

use super::{SceneKind, SceneState, unit_circle};
use crate::pack::family::Capability;
use crate::pack::{Range, Table};
use serde::Serialize;
use std::collections::BTreeSet;

/// Step of the traced curve of a scene, in units of its parameter.
const TRACE_STEP: i32 = 5;

/// A parameter of the model: its domain, and its value when the geometry is open.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ParamView {
    /// Name.
    pub name: &'static str,
    /// Smallest value.
    pub min: i32,
    /// Largest value.
    pub max: i32,
    /// The current value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<i32>,
    /// A pointer may settle on the multiples of this (the landmark values of the
    /// model); typed and keyed values are never moved. Absent: no landmarks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snap: Option<i32>,
}

/// Why a state is marked on the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkRole {
    /// A state an explanation step talks about.
    Step,
    /// Where a prediction started.
    Start,
    /// Where a prediction is tested.
    Target,
}

/// A state marked on the model beside the live one.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Mark {
    /// Why it is marked.
    pub role: MarkRole,
    /// The parameter values.
    pub values: Vec<i32>,
    /// Where the state is drawn, in model coordinates.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub point: Option<(f64, f64)>,
    /// The output of the model there, when it may be shown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
}

/// A plotted function as points.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Plot {
    /// Horizontal range.
    pub x: Range,
    /// Vertical window.
    pub y: Range,
    /// `(x, y)`; `y` is `null` where the function is undefined.
    pub points: Vec<(f64, Option<f64>)>,
}

/// Everything a host draws of the scene of a task right now.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Board {
    /// The kind of the scene: a model name, `function_plot` or `table_only`.
    pub kind: &'static str,
    /// The open capabilities, in name order. The frame is always drawn.
    pub capabilities: Vec<&'static str>,
    /// The parameters of a model.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<ParamView>,
    /// Where the live state is drawn (geometry).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub point: Option<(f64, f64)>,
    /// The output of the model at the live state (readout).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub readout: Option<f64>,
    /// The curve the model has traced up to the live state (geometry and controls).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub trace: Vec<(f64, f64)>,
    /// A plotted function (geometry).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plot: Option<Plot>,
    /// The table (table).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub table: Option<Table>,
    /// States marked beside the live one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<Mark>,
}

/// Where `state` is drawn in the coordinates of its model, for the kinds that have a
/// picture of a point.
pub fn point(state: &SceneState) -> Option<(f64, f64)> {
    match state.kind() {
        SceneKind::UnitCircle => {
            let a = f64::from(state.values()[0]);
            // The cosine as the sine a quarter turn on: exact at the quarter turns.
            let x = unit_circle::sine_height(a + 90.0).ok()?;
            let y = unit_circle::sine_height(a).ok()?;
            Some((x, y))
        }
        _ => None,
    }
}

/// A mark at `state`; its value is given only when `with_value`.
pub fn mark(role: MarkRole, state: &SceneState, with_value: bool) -> Mark {
    Mark {
        role,
        values: state.values().to_vec(),
        point: point(state),
        value: with_value.then(|| state.readout()),
    }
}

/// The curve traced from the start of the first parameter up to `state`.
fn trace(state: &SceneState) -> Vec<(f64, f64)> {
    let spec = state.kind().params()[0];
    let now = state.values()[0];
    let mut xs: Vec<i32> = (spec.min..=now).step_by(TRACE_STEP as usize).collect();
    if xs.last() != Some(&now) {
        xs.push(now);
    }
    xs.into_iter()
        .filter_map(|x| {
            let x = f64::from(x);
            state.output_at(x).map(|y| (x, y))
        })
        .collect()
}

/// The board of a model at `state`. `table` is the table of the task, if it has one.
pub fn model(
    state: &SceneState,
    open: &BTreeSet<Capability>,
    table: Option<&Table>,
    marks: Vec<Mark>,
) -> Board {
    let geometry = open.contains(&Capability::Geometry);
    let traced = geometry
        && open.contains(&Capability::Controls)
        && matches!(state.kind(), SceneKind::UnitCircle | SceneKind::Harmonic);
    Board {
        kind: state.kind().name(),
        capabilities: open.iter().map(|c| c.name()).collect(),
        params: state
            .kind()
            .params()
            .iter()
            .zip(state.values())
            .map(|(p, &v)| ParamView {
                name: p.name,
                min: p.min,
                max: p.max,
                value: geometry.then_some(v),
                snap: state.kind().landmark_step(),
            })
            .collect(),
        point: geometry.then(|| point(state)).flatten(),
        readout: open.contains(&Capability::Readout).then(|| state.readout()),
        trace: if traced { trace(state) } else { Vec::new() },
        plot: None,
        table: open
            .contains(&Capability::Table)
            .then(|| table.cloned())
            .flatten(),
        marks,
    }
}

/// The frame of a model no state of which is shown (a task without a scene of its own
/// whose explanations use the model).
pub fn frame(kind: SceneKind, marks: Vec<Mark>) -> Board {
    Board {
        kind: kind.name(),
        capabilities: Vec::new(),
        params: Vec::new(),
        point: None,
        readout: None,
        trace: Vec::new(),
        plot: None,
        table: None,
        marks,
    }
}

/// The board of a plotted function or a table.
pub fn fixed(
    kind: &'static str,
    open: &BTreeSet<Capability>,
    plot: Option<Plot>,
    table: Option<&Table>,
) -> Board {
    Board {
        kind,
        capabilities: open.iter().map(|c| c.name()).collect(),
        params: Vec::new(),
        point: None,
        readout: None,
        trace: Vec::new(),
        plot: open
            .contains(&Capability::Geometry)
            .then_some(plot)
            .flatten(),
        table: open
            .contains(&Capability::Table)
            .then(|| table.cloned())
            .flatten(),
        marks: Vec::new(),
    }
}
