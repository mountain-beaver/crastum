//! The visuals a reply may ask for, checked before the page sees them. A model never
//! supplies a computed value: scene parameters must lie within the bounds of atlas-core, the
//! points of a plot are computed by its expression engine, and an SVG is rebuilt from an
//! allowlist.

use atlas_core::expr::Expr;
use atlas_core::limits::check_json_limits;
use atlas_core::scene::{SceneKind, SceneState};
use serde::{Deserialize, Serialize};

use super::stream::MAX_BLOCK_BYTES;
use super::svg::{SvgError, sanitize};
use crate::converse::Lens;

/// Most visuals of one reply; later ones become [`VisualBlock::Failed`].
pub const MAX_VISUALS: usize = 4;
/// Most failed-visual placeholders of one reply; not counted against [`MAX_VISUALS`].
pub const MAX_FAILED_VISUALS: usize = 4;
/// Most JSON bytes of the visuals of one reply (they are stored with the message).
pub const MAX_VISUALS_BYTES: usize = 96 * 1024;
/// Most marked states of a scene.
pub const MAX_MARKS: usize = 6;
/// Points of a plot.
pub const PLOT_POINTS: usize = 201;
/// Rows of a plot's table.
pub const TABLE_ROWS: usize = 9;
/// Longest title, in characters.
pub const MAX_TITLE_CHARS: usize = 120;
/// Largest plot coordinate.
const MAX_COORD: f64 = 1e6;
/// Values beyond this are gaps.
const MAX_VALUE: f64 = 1e9;

/// A point of a plot: `x`, and `y` or null where the function has no value.
pub type PlotPoint = (f64, Option<f64>);

/// A checked visual.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum VisualBlock {
    /// Moves the interactive model beside the chat.
    SceneUpdate {
        /// Which model.
        scene: SceneKind,
        /// Its parameters in pack units.
        params: Vec<i32>,
        /// Lens of the Ferris wheel.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lens: Option<Lens>,
        /// First parameter where the movement starts.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        start: Option<i32>,
        /// First parameter where it ends.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<i32>,
        /// Marked values of the first parameter.
        #[serde(default)]
        marks: Vec<i32>,
    },
    /// The graph of a function of `x`.
    FunctionPlot {
        /// Title.
        title: String,
        /// The expression, as atlas-core read it.
        expr: String,
        /// Horizontal range.
        x: (f64, f64),
        /// Vertical range.
        y: (f64, f64),
        /// [`PLOT_POINTS`] points from left to right.
        points: Vec<PlotPoint>,
        /// [`TABLE_ROWS`] rows for the table under the graph.
        table: Vec<PlotPoint>,
        /// The number (1 to 3) of the words and symbols the curve shares its colour with.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        link: Option<u8>,
    },
    /// A diagram.
    Svg {
        /// Title (also the text alternative).
        title: String,
        /// SVG rebuilt by [`sanitize`].
        svg: String,
    },
    /// A visual block that could not be shown (malformed, too large or over the limit).
    Failed,
}

/// A visual and its place in the reply.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedVisual {
    /// Offset into the reply text in UTF-16 units (an index of a JavaScript string).
    pub at: usize,
    /// The visual.
    pub block: VisualBlock,
}

/// Why a block is dropped (tests; the learner sees the text without it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VisualError {
    /// Not one JSON object of a known kind with the fields it needs.
    Json,
    /// A scene update without a model on the screen.
    NoScene,
    /// Scene values outside the bounds of the model.
    Scene,
    /// The title is empty, too long or has control characters.
    Title,
    /// A plot range that is empty, reversed or too large.
    Range,
    /// The expression engine refused the expression.
    Expr(&'static str),
    /// The function has no value in the range.
    Undefined,
    /// The diagram was refused.
    Svg(SvgError),
}

/// What the model writes. Unknown fields are ignored; every known one is checked.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Raw {
    SceneUpdate {
        params: Vec<f64>,
        #[serde(default)]
        lens: Option<Lens>,
        #[serde(default)]
        start: Option<f64>,
        #[serde(default)]
        target: Option<f64>,
        #[serde(default)]
        marks: Vec<f64>,
    },
    FunctionPlot {
        #[serde(default)]
        title: Option<String>,
        expr: String,
        x: (f64, f64),
        #[serde(default)]
        y: Option<(f64, f64)>,
        /// Any JSON: a wrong link costs the colour, not the plot.
        #[serde(default)]
        link: serde_json::Value,
    },
    Svg {
        title: String,
        svg: String,
    },
}

/// Reads and checks the content of one `atlas-visual` block.
pub fn parse_visual(json: &str, scene: Option<SceneKind>) -> Result<VisualBlock, VisualError> {
    check_json_limits(json, MAX_BLOCK_BYTES, 4).map_err(|_| VisualError::Json)?;
    match serde_json::from_str::<Raw>(json).map_err(|_| VisualError::Json)? {
        Raw::SceneUpdate {
            params,
            lens,
            start,
            target,
            marks,
        } => scene_update(
            scene.ok_or(VisualError::NoScene)?,
            &params,
            lens,
            start,
            target,
            &marks,
        ),
        Raw::FunctionPlot {
            title,
            expr,
            x,
            y,
            link,
        } => {
            let link = link.as_u64().filter(|n| (1..=3).contains(n));
            function_plot(title, &expr, x, y, link.map(|n| n as u8))
        }
        Raw::Svg { title, svg } => Ok(VisualBlock::Svg {
            title: checked_title(&title)?,
            svg: sanitize(&svg).map_err(VisualError::Svg)?,
        }),
    }
}

fn checked_title(s: &str) -> Result<String, VisualError> {
    let s = s.trim();
    if s.is_empty() || s.chars().count() > MAX_TITLE_CHARS || s.chars().any(char::is_control) {
        return Err(VisualError::Title);
    }
    Ok(s.to_owned())
}

fn scene_update(
    kind: SceneKind,
    params: &[f64],
    lens: Option<Lens>,
    start: Option<f64>,
    target: Option<f64>,
    marks: &[f64],
) -> Result<VisualBlock, VisualError> {
    let state = SceneState::from_f64(kind, params).map_err(|_| VisualError::Scene)?;
    // A position is a value of the first parameter with the others as they are.
    let position = |v: f64| {
        let mut p = params.to_vec();
        p[0] = v;
        SceneState::from_f64(kind, &p)
            .map(|s| s.values()[0])
            .map_err(|_| VisualError::Scene)
    };
    if marks.len() > MAX_MARKS || (lens.is_some() && kind != SceneKind::UnitCircle) {
        return Err(VisualError::Scene);
    }
    Ok(VisualBlock::SceneUpdate {
        scene: kind,
        params: state.values().to_vec(),
        lens,
        start: start.map(position).transpose()?,
        target: target.map(position).transpose()?,
        marks: marks
            .iter()
            .map(|m| position(*m))
            .collect::<Result<_, _>>()?,
    })
}

/// Eight significant digits: enough for a graph, short in the stored message.
fn rounded(v: f64) -> f64 {
    format!("{v:.7e}").parse().unwrap_or(v) + 0.0
}

fn range_ok((lo, hi): (f64, f64)) -> bool {
    lo.abs() <= MAX_COORD && hi.abs() <= MAX_COORD && hi - lo >= 1e-6
}

/// `count` points from `x.0` to `x.1`.
fn sample(f: &Expr, x: (f64, f64), count: usize) -> Vec<PlotPoint> {
    (0..count)
        .map(|i| {
            let at = x.0 + (x.1 - x.0) * i as f64 / (count - 1) as f64;
            // Zero must be zero: a rounding residue would hide a pole or an exact value.
            let at = if at.abs() < (x.1 - x.0) * 1e-12 {
                0.0
            } else {
                at
            };
            let y = f.eval(&[at]);
            let y = (y.is_finite() && y.abs() <= MAX_VALUE).then(|| rounded(y));
            (rounded(at), y)
        })
        .collect()
}

/// A vertical range for the points, not stretched by a few values near a pole.
fn fitted(points: &[PlotPoint]) -> Option<(f64, f64)> {
    let mut ys: Vec<f64> = points.iter().filter_map(|p| p.1).collect();
    if ys.is_empty() {
        return None;
    }
    ys.sort_by(f64::total_cmp);
    let edge = ys.len() / 50;
    let (lo, hi) = (ys[edge], ys[ys.len() - 1 - edge]);
    let pad = if hi > lo { (hi - lo) * 0.08 } else { 1.0 };
    Some((rounded(lo - pad), rounded(hi + pad)))
}

/// Opens a gap where the curve jumps across the whole vertical range (a pole of `tan x` or
/// `1/x`), so the view never draws a vertical line there.
fn break_jumps(points: &mut [PlotPoint], (lo, hi): (f64, f64)) {
    for i in 1..points.len() {
        if let (Some(a), Some(b)) = (points[i - 1].1, points[i].1)
            && ((a < lo && b > hi) || (a > hi && b < lo))
        {
            points[i].1 = None;
        }
    }
}

fn function_plot(
    title: Option<String>,
    expr: &str,
    x: (f64, f64),
    y: Option<(f64, f64)>,
    link: Option<u8>,
) -> Result<VisualBlock, VisualError> {
    // Models often write the whole equation.
    let expr = match expr.split_once('=') {
        Some((left, right)) if matches!(left.trim(), "y" | "f(x)") => right.trim(),
        _ => expr.trim(),
    };
    let f = Expr::parse(expr, &["x"]).map_err(|e| VisualError::Expr(e.code()))?;
    if !range_ok(x) || y.is_some_and(|y| !range_ok(y)) {
        return Err(VisualError::Range);
    }
    let mut points = sample(&f, x, PLOT_POINTS);
    let y = match (fitted(&points), y) {
        (None, _) => return Err(VisualError::Undefined),
        (Some(fit), given) => given.unwrap_or(fit),
    };
    break_jumps(&mut points, y);
    Ok(VisualBlock::FunctionPlot {
        title: match title {
            Some(t) => checked_title(&t)?,
            None => format!("y = {expr}"),
        },
        expr: expr.to_owned(),
        x,
        y,
        table: sample(&f, x, TABLE_ROWS),
        points,
        link,
    })
}
