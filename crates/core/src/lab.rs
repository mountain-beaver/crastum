//! The solids lab through the core (stage 04; out/02 listed the lab prediction as the one
//! place the UI still graded).
//!
//! The lab is an ordinary schema 2 pack, [`SOLIDS_PACK`] (`packs/lab/solids.json`, id
//! `atlas.solids`), whose tasks use the `solid` scene kind: a cylinder or cone with a
//! table of slice areas that the validator recomputes. The prediction ("a cone of the
//! same base and height holds one third") is a choice task, the volumes and the slice
//! area are numeric tasks, the formula is an expression task: sessions and checks grade
//! them like any other pack. [`reading`] gives the live numbers while the learner moves
//! the controls, so the UI never computes a measurement itself.

use crate::pack::{Cell, Pack, PackError, Table};
use crate::scene::solid::{self, Camera, Fallback, Measurements, SolidKind, SolidParams};
use serde::{Deserialize, Serialize};

/// The solids lab pack, compiled in.
pub const SOLIDS_PACK: &str = include_str!("../../../packs/lab/solids.json");

/// Slice heights (percent of the height) listed in a reading's table.
pub const TABLE_PERCENTS: [u32; 5] = [0, 25, 50, 75, 100];

/// Parses the lab pack.
pub fn solids_pack() -> Result<Pack, PackError> {
    Pack::parse(SOLIDS_PACK)
}

/// The lab's controls.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LabControls {
    /// Cylinder or cone.
    pub shape: SolidKind,
    /// Base radius, 1 to 5 cm.
    pub radius_cm: f64,
    /// Height, 2 to 9 cm.
    pub height_cm: f64,
    /// Slice height, 0 to 100 % of the height.
    pub slice_percent: f64,
}

/// What the lab shows for its controls: the measurements and the non-visual table.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LabReading {
    /// Volume and slice at the current slice height.
    pub measurements: Measurements,
    /// Slice area at [`TABLE_PERCENTS`] and at the current slice height (when it is
    /// not one of them), in percent order.
    pub table: Table,
}

/// The reading for `c`, or the names of the controls out of their domain (`radius_cm`,
/// `height_cm`, `slice_percent`).
pub fn reading(c: &LabControls) -> Result<LabReading, Vec<&'static str>> {
    let params = |q: f64| SolidParams {
        kind: c.shape,
        radius_cm: c.radius_cm,
        height_cm: c.height_cm,
        slice_fraction: q,
        camera: Camera {
            yaw: 0.0,
            pitch: 0.0,
        },
        fallback: Fallback::Table,
    };
    // Report the request's control names (the geometry calls it `slice_fraction`).
    let rename = |fields: Vec<&'static str>| -> Vec<&'static str> {
        fields
            .into_iter()
            .map(|f| {
                if f == "slice_fraction" {
                    "slice_percent"
                } else {
                    f
                }
            })
            .collect()
    };
    let measurements = solid::measure(&params(c.slice_percent / 100.0)).map_err(rename)?;
    let mut percents: Vec<f64> = TABLE_PERCENTS.iter().map(|&p| f64::from(p)).collect();
    if !percents.contains(&c.slice_percent) {
        percents.push(c.slice_percent);
        percents.sort_by(f64::total_cmp);
    }
    let mut rows = Vec::new();
    for p in percents {
        let m = solid::measure(&params(p / 100.0)).map_err(rename)?;
        rows.push(vec![Cell::Number(p), Cell::Number(m.slice_area_in_pi_cm2)]);
    }
    Ok(LabReading {
        measurements,
        table: Table {
            caption: format!(
                "Slice area of the {} at heights above the base",
                match c.shape {
                    SolidKind::Cylinder => "cylinder",
                    SolidKind::Cone => "cone",
                }
            ),
            columns: vec![
                "slice height (% of height)".to_owned(),
                "slice area (multiples of π cm²)".to_owned(),
            ],
            rows,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lab_pack_is_valid_and_uses_solid_scenes() {
        let pack = solids_pack().expect("lab pack");
        assert_eq!(pack.id().as_str(), "atlas.solids");
        let solids = pack
            .tasks()
            .iter()
            .filter(|t| t.scene.as_ref().is_some_and(|s| s.kind_name() == "solid"))
            .count();
        assert!(solids >= 3);
    }

    #[test]
    fn reading_recomputes_the_table() {
        let r = reading(&LabControls {
            shape: SolidKind::Cone,
            radius_cm: 3.0,
            height_cm: 6.0,
            slice_percent: 40.0,
        })
        .expect("in domain");
        assert!((r.measurements.volume_in_pi_cm3 - 18.0).abs() < 1e-12);
        assert!((r.measurements.slice_area_in_pi_cm2 - 3.24).abs() < 1e-12);
        assert_eq!(r.table.rows.len(), 6);
        assert_eq!(r.table.rows[2][0], Cell::Number(40.0));
        let bad = reading(&LabControls {
            shape: SolidKind::Cylinder,
            radius_cm: 9.0,
            height_cm: f64::NAN,
            slice_percent: 200.0,
        });
        assert_eq!(bad, Err(vec!["radius_cm", "height_cm", "slice_percent"]));
    }
}
