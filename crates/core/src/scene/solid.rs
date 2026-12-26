//! Solids lab: cylinder and cone geometry, and validation of a `scene_3d` proposal as a
//! skill would return it (reference `contracts/skill-examples.json`).
//!
//! Domains (reference DESIGN.md): radius 1–5 cm, height 2–9 cm, slice fraction `q` from
//! 0 to 1 above the base. Volumes and areas are returned as multiples of π so tests can
//! compare them exactly. Camera angles never change a measurement.

use serde::{Deserialize, Serialize};

/// Solid shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SolidKind {
    /// Right circular cylinder.
    Cylinder,
    /// Right circular cone with its apex on top.
    Cone,
}

/// Camera orientation in radians. Presentation only.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Camera {
    /// Rotation around the vertical axis.
    pub yaw: f64,
    /// Elevation.
    pub pitch: f64,
}

/// Non-visual equivalent the view must offer for a solid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fallback {
    /// A numerical table.
    Table,
}

/// Parameters of a solid with a horizontal slice.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SolidParams {
    /// Shape.
    pub kind: SolidKind,
    /// Base radius in centimetres, 1 to 5.
    pub radius_cm: f64,
    /// Height in centimetres, 2 to 9.
    pub height_cm: f64,
    /// Height of the slice as a fraction of the height, 0 to 1.
    pub slice_fraction: f64,
    /// Camera orientation.
    pub camera: Camera,
    /// Required non-visual equivalent.
    pub fallback: Fallback,
}

/// Field names that are out of their domain or not finite, in a fixed order:
/// `radius_cm`, `height_cm`, `slice_fraction`, `camera`. Empty when valid.
pub fn invalid_fields(p: &SolidParams) -> Vec<&'static str> {
    let mut out = Vec::new();
    let within = |v: f64, lo: f64, hi: f64| v.is_finite() && (lo..=hi).contains(&v);
    if !within(p.radius_cm, 1.0, 5.0) {
        out.push("radius_cm");
    }
    if !within(p.height_cm, 2.0, 9.0) {
        out.push("height_cm");
    }
    if !within(p.slice_fraction, 0.0, 1.0) {
        out.push("slice_fraction");
    }
    if !(p.camera.yaw.is_finite() && p.camera.pitch.is_finite()) {
        out.push("camera");
    }
    out
}

/// Measurements of a valid solid, in multiples of π where noted.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Measurements {
    /// Volume / π in cm³: `r²h` for a cylinder, `r²h/3` for a cone.
    pub volume_in_pi_cm3: f64,
    /// Radius of the slice in cm: `r` for a cylinder, `r(1 − q)` for a cone.
    pub slice_radius_cm: f64,
    /// Slice area / π in cm²: `ρ²`.
    pub slice_area_in_pi_cm2: f64,
}

/// Measures a solid. Returns the invalid field names instead when the input is out of domain.
pub fn measure(p: &SolidParams) -> Result<Measurements, Vec<&'static str>> {
    let bad = invalid_fields(p);
    if !bad.is_empty() {
        return Err(bad);
    }
    let (r, h, q) = (p.radius_cm, p.height_cm, p.slice_fraction);
    let (volume, rho) = match p.kind {
        SolidKind::Cylinder => (r * r * h, r),
        SolidKind::Cone => (r * r * h / 3.0, r * (1.0 - q)),
    };
    Ok(Measurements {
        volume_in_pi_cm3: volume,
        slice_radius_cm: rho,
        slice_area_in_pi_cm2: rho * rho,
    })
}

/// Output type tag of a solid proposal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalType {
    /// A three-dimensional scene.
    #[serde(rename = "scene_3d")]
    Scene3d,
}

/// A typed skill output proposing a solid scene. Unknown keys are rejected.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SolidProposal {
    /// Must be `scene_3d`.
    #[serde(rename = "type")]
    pub kind: ProposalType,
    /// The proposed solid.
    pub payload: SolidParams,
    /// Identifiers from the request context that the proposal cites.
    pub references: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cone(r: f64, h: f64, q: f64) -> SolidParams {
        SolidParams {
            kind: SolidKind::Cone,
            radius_cm: r,
            height_cm: h,
            slice_fraction: q,
            camera: Camera {
                yaw: 0.4,
                pitch: 0.36,
            },
            fallback: Fallback::Table,
        }
    }

    #[test]
    fn cone_and_cylinder() {
        let m = measure(&cone(2.0, 3.0, 0.5)).expect("valid");
        assert_eq!(m.volume_in_pi_cm3, 4.0);
        assert_eq!(m.slice_radius_cm, 1.0);
        assert_eq!(m.slice_area_in_pi_cm2, 1.0);
        let mut c = cone(3.0, 6.0, 1.0);
        c.kind = SolidKind::Cylinder;
        let m = measure(&c).expect("valid");
        assert_eq!(m.volume_in_pi_cm3, 54.0);
        assert_eq!(m.slice_radius_cm, 3.0, "cylinder slice keeps the radius");
        assert_eq!(
            measure(&cone(5.0, 9.0, 1.0))
                .expect("valid")
                .slice_radius_cm,
            0.0
        );
    }

    #[test]
    fn camera_never_changes_measurements() {
        let a = cone(2.0, 3.0, 0.25);
        let mut b = a;
        b.camera = Camera {
            yaw: 2.0,
            pitch: -1.0,
        };
        assert_eq!(measure(&a), measure(&b));
    }

    #[test]
    fn bounds_and_non_finite() {
        assert_eq!(
            measure(&cone(-2.0, 3.0, 1.2)),
            Err(vec!["radius_cm", "slice_fraction"])
        );
        assert_eq!(measure(&cone(2.0, f64::NAN, 0.0)), Err(vec!["height_cm"]));
        let mut c = cone(2.0, 3.0, 0.0);
        c.camera.yaw = f64::INFINITY;
        assert_eq!(measure(&c), Err(vec!["camera"]));
    }
}
