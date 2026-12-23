//! Unit circle: the height of the point at a given angle is its sine.

use std::fmt;

/// Error returned when an angle cannot be evaluated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AngleError {
    /// The angle was NaN or infinite.
    NotFinite,
}

impl fmt::Display for AngleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AngleError::NotFinite => f.write_str("angle must be a finite number of degrees"),
        }
    }
}

impl std::error::Error for AngleError {}

/// Height (y coordinate) of the unit-circle point at `angle_deg` degrees, i.e. `sin(angle)`.
///
/// Any finite angle is accepted; it is reduced to `[0, 360)` first. Multiples of 90°
/// return exact anchors (`0`, `1`, `0`, `-1`) so labels never show `1.2e-16`. Other
/// angles are folded into the first quadrant before evaluation. The sign is taken
/// before reduction, so `h(-a) == -h(a)` holds exactly for every finite `a`;
/// `h(180 - a) == h(a)` holds whenever `180 - a` is exactly representable.
pub fn sine_height(angle_deg: f64) -> Result<f64, AngleError> {
    if !angle_deg.is_finite() {
        return Err(AngleError::NotFinite);
    }
    // Odd symmetry: evaluate |angle| and reapply the sign at the end.
    let sign = if angle_deg < 0.0 { -1.0 } else { 1.0 };
    // rem_euclid of a non-negative value is exact, but guard the [0, 360) bound anyway.
    let mut r = angle_deg.abs().rem_euclid(360.0);
    if r >= 360.0 {
        r = 0.0;
    }
    let value = if r == 0.0 || r == 180.0 {
        0.0
    } else if r == 90.0 {
        1.0
    } else if r == 270.0 {
        -1.0
    } else if r < 90.0 {
        first_quadrant(r)
    } else if r < 180.0 {
        first_quadrant(180.0 - r)
    } else if r < 270.0 {
        -first_quadrant(r - 180.0)
    } else {
        -first_quadrant(360.0 - r)
    };
    // Never return -0.0.
    Ok(if value == 0.0 { 0.0 } else { sign * value })
}

fn first_quadrant(deg: f64) -> f64 {
    deg.to_radians().sin()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h(a: f64) -> f64 {
        sine_height(a).expect("finite angle")
    }

    #[test]
    fn odd_symmetry_is_exact_for_inexact_angles() {
        for a in [0.1, 0.3, 1e-15, 33.33, 123.456, 359.9, 1e9 + 0.7] {
            assert_eq!(h(-a), -h(a), "angle {a}");
        }
        let tiny = h(-1e-15);
        assert!(tiny < 0.0 && tiny > -1e-16, "got {tiny}");
        assert!(h(-0.0).is_sign_positive());
        assert!(h(-180.0).is_sign_positive());
    }

    #[test]
    fn exact_anchors() {
        assert_eq!(h(0.0), 0.0);
        assert_eq!(h(90.0), 1.0);
        assert_eq!(h(180.0), 0.0);
        assert_eq!(h(270.0), -1.0);
        assert_eq!(h(360.0), 0.0);
    }

    #[test]
    fn anchors_beyond_one_turn_and_negative() {
        assert_eq!(h(450.0), 1.0);
        assert_eq!(h(-90.0), -1.0);
        assert_eq!(h(-270.0), 1.0);
        assert_eq!(h(-360.0), 0.0);
        assert_eq!(h(720.0 + 270.0), -1.0);
    }

    #[test]
    fn negative_zero_is_zero() {
        assert_eq!(h(-0.0), 0.0);
    }

    #[test]
    fn known_values_from_tables() {
        // Independent table values (not computed with the same formula).
        let table = [
            (30.0, 0.5),
            (45.0, std::f64::consts::FRAC_1_SQRT_2),
            (55.0, 0.819_152_044_288_991_8),
            (60.0, 0.866_025_403_784_438_6),
            (210.0, -0.5),
            (330.0, -0.5),
        ];
        for (angle, expected) in table {
            let got = h(angle);
            assert!(
                (got - expected).abs() < 1e-15,
                "h({angle}) = {got}, expected {expected}"
            );
        }
    }

    #[test]
    fn symmetry_is_exact() {
        for a in [1.0, 12.5, 30.0, 55.0, 89.999] {
            assert_eq!(h(180.0 - a), h(a), "supplement of {a}");
            assert_eq!(h(-a), -h(a), "odd symmetry at {a}");
            assert_eq!(h(a + 360.0), h(a), "period at {a}");
        }
    }

    #[test]
    fn stays_within_unit_range() {
        let mut a = -1080.0;
        while a <= 1080.0 {
            let v = h(a);
            assert!((-1.0..=1.0).contains(&v), "h({a}) = {v}");
            a += 0.25;
        }
    }

    #[test]
    fn rejects_non_finite() {
        assert_eq!(sine_height(f64::NAN), Err(AngleError::NotFinite));
        assert_eq!(sine_height(f64::INFINITY), Err(AngleError::NotFinite));
        assert_eq!(sine_height(f64::NEG_INFINITY), Err(AngleError::NotFinite));
    }
}
