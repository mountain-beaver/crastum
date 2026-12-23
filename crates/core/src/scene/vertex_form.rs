//! Parabola in vertex form. The pack vector `[a2, h, k]` means `y = (a2 / 2)(x − h)² + k`.
//!
//! `a2 = 0` is a constant line with no unique vertex: valid as a start state, never as a
//! goal (enforced by pack validation).

use super::{SceneKind, SceneState};

/// `y = (a2 / 2)(x − h)² + k` at `x`.
pub fn y(a2: i32, h: i32, k: i32, x: f64) -> f64 {
    let d = x - f64::from(h);
    f64::from(a2) / 2.0 * d * d + f64::from(k)
}

/// The vertex `(h, k)` of a vertex-form state, or `None` for another scene kind or for
/// `a2 = 0`, which has no unique vertex.
pub fn vertex(state: &SceneState) -> Option<(f64, f64)> {
    let v = state.values();
    (state.kind() == SceneKind::VertexForm && v[0] != 0).then(|| (f64::from(v[1]), f64::from(v[2])))
}

/// Rise one unit away from the vertex: `y(h + 1) − y(h) = a2 / 2`.
pub fn rise_one_unit(a2: i32) -> f64 {
    f64::from(a2) / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_points() {
        // [2, 2, -1]: y = (x - 2)^2 - 1
        assert_eq!(y(2, 2, -1, 2.0), -1.0);
        assert_eq!(y(2, 2, -1, 3.0), 0.0);
        assert_eq!(y(2, 2, -1, 0.0), 3.0);
        // [-2, -2, 2]: opens down, peak at (-2, 2)
        assert_eq!(y(-2, -2, 2, -1.0), 1.0);
        // [1, 0, -2]: half the original rise
        assert_eq!(rise_one_unit(1), 0.5);
        assert_eq!(y(1, 0, -2, 1.0) - y(1, 0, -2, 0.0), 0.5);
    }

    #[test]
    fn vertex_requires_nonzero_a2() {
        let s = SceneState::new(SceneKind::VertexForm, &[4, 2, -1]).expect("valid");
        assert_eq!(vertex(&s), Some((2.0, -1.0)));
        let flat = SceneState::new(SceneKind::VertexForm, &[0, 2, -1]).expect("valid");
        assert_eq!(vertex(&flat), None);
    }
}
