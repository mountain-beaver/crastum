//! The solids lab through the core (out/02 limitation: the lab prediction was graded in
//! the UI). The lab pack validates, its answers are recomputed here with plain
//! arithmetic, its tables are recomputed by the validator, the `solid` scene refuses
//! out-of-domain solids and tables that give an answer away, and sessions grade the
//! prediction with the misconception repair.

use atlas_core::answer::Answer;
use atlas_core::expr::{Expr, sample_points};
use atlas_core::lab::{LabControls, SOLIDS_PACK, reading, solids_pack};
use atlas_core::model::{AttemptId, ClientEventId, Mode, SessionId, TaskId, UtcMillis};
use atlas_core::pack::{Cell, Pack, Scene};
use atlas_core::scene::solid::SolidKind;
use atlas_core::session::Session;
use serde_json::Value;

fn tid(s: &str) -> TaskId {
    TaskId::new(s).expect("id")
}

fn numeric_key(pack: &Pack, task: &str) -> f64 {
    let t = pack.task(&tid(task)).expect("task");
    match t.answer.solution() {
        Answer::Numeric { value } => value,
        other => panic!("{task}: {other:?}"),
    }
}

#[test]
fn the_lab_pack_answers_are_recomputed_independently() {
    let pack = solids_pack().expect("valid lab pack");
    assert_eq!(pack.id().as_str(), "atlas.solids");
    // Cylinder r = 3, h = 6: V / π = r² h.
    assert_eq!(numeric_key(&pack, "cylinder-volume"), 3.0 * 3.0 * 6.0);
    // Cone r = 3, h = 6: V / π = r² h / 3.
    assert_eq!(numeric_key(&pack, "cone-volume"), 3.0 * 3.0 * 6.0 / 3.0);
    // Cone r = 4, h = 8 halfway up: slice radius 2, area / π = 4.
    assert_eq!(numeric_key(&pack, "cone-slice"), (4.0f64 * 0.5).powi(2));
    // The formula equals r² h / 3 at sample points.
    let t = pack.task(&tid("cone-formula")).expect("task");
    let Answer::Expression { text } = t.answer.solution() else {
        panic!("expression");
    };
    let e = Expr::parse(&text, &["r", "h"]).expect("parses");
    for p in sample_points(&[(1.0, 5.0), (2.0, 9.0)], 16, 7) {
        assert!((e.eval(&p) - p[0] * p[0] * p[1] / 3.0).abs() < 1e-9);
    }
    // Every solid table row equals the slice area recomputed here.
    for t in pack.tasks() {
        let Some(Scene::Solid {
            shape,
            radius_cm,
            height_cm,
            table,
        }) = &t.scene
        else {
            continue;
        };
        assert!((2.0..=9.0).contains(height_cm));
        for row in &table.rows {
            let (Cell::Number(pct), Cell::Number(area)) = (&row[0], &row[1]) else {
                panic!("numeric rows");
            };
            let rho = match shape {
                SolidKind::Cylinder => *radius_cm,
                SolidKind::Cone => radius_cm * (1.0 - pct / 100.0),
            };
            assert!(
                (rho * rho - area).abs() < 1e-9,
                "{} row {pct}",
                t.id.as_str()
            );
        }
    }
}

#[test]
fn the_prediction_is_graded_in_the_core_with_its_repair() {
    let pack = solids_pack().expect("lab pack");
    let task = tid("predict-cone");
    // The options are the reference lab's three choices.
    let view = pack.task(&task).expect("task").view(1);
    let text = serde_json::to_string(&view).expect("json");
    for option in ["It stays the same", "It halves", "It falls to one third"] {
        assert!(text.contains(option));
    }
    assert!(!text.contains("\"correct\""), "the view has no key");
    let mut s = Session::begin(
        SessionId::new("lab-1").expect("id"),
        &pack,
        &task,
        Mode::Guided,
        3,
    )
    .expect("session");
    let choose = |key: &str| Answer::Key { key: key.into() };
    let wrong = s
        .submit(
            ClientEventId::new("e1").expect("id"),
            choose("half"),
            AttemptId::new("a1").expect("id"),
            UtcMillis(1),
        )
        .expect("graded");
    assert_eq!(wrong.receipt.correct, Some(false));
    assert_eq!(
        wrong.receipt.misconception.as_ref().map(|m| m.tag.as_str()),
        Some("cone-half-cylinder")
    );
    let right = s
        .submit(
            ClientEventId::new("e2").expect("id"),
            choose("third"),
            AttemptId::new("a2").expect("id"),
            UtcMillis(2),
        )
        .expect("graded");
    assert_eq!(right.receipt.solved, Some(true));
}

fn edit(f: impl Fn(&mut Value)) -> Vec<String> {
    let mut v: Value = serde_json::from_str(SOLIDS_PACK).expect("json");
    f(&mut v);
    let report = Pack::check(&v.to_string());
    report
        .problems
        .into_iter()
        .map(|p| format!("{} {}", p.code, p.path))
        .collect()
}

#[test]
fn the_solid_scene_is_validated() {
    assert!(Pack::check(SOLIDS_PACK).valid);
    // A table value off by more than 10⁻³ is refused.
    let p = edit(|v| v["tasks"][2]["scene"]["table"]["rows"][1][1] = 5.1.into());
    assert_eq!(p, ["table_mismatch /tasks/2/scene/table/rows/1/1"]);
    // Out of the lab's domain.
    let p = edit(|v| v["tasks"][2]["scene"]["radius_cm"] = 6.into());
    assert_eq!(p, ["number_out_of_range /tasks/2/scene/radius_cm"]);
    let p = edit(|v| v["tasks"][2]["scene"]["height_cm"] = 1.into());
    assert_eq!(p, ["number_out_of_range /tasks/2/scene/height_cm"]);
    let p = edit(|v| v["tasks"][2]["scene"]["shape"] = "sphere".into());
    assert_eq!(p, ["unknown_scene /tasks/2/scene/shape"]);
    let p = edit(|v| v["tasks"][2]["scene"]["table"]["rows"][0][0] = 120.into());
    assert_eq!(p, ["table_input_invalid /tasks/2/scene/table/rows/0/0"]);
    // A table that lists the asked slice area gives the answer away.
    let p = edit(|v| {
        v["tasks"][3]["scene"]["table"]["rows"]
            .as_array_mut()
            .expect("rows")
            .push(serde_json::json!([50, 4]))
    });
    assert_eq!(p, ["scene_reveals_answer /tasks/3/scene/table"]);
    // An integer answer, or an answer equal to a slice height, is revealed too.
    let p = edit(|v| v["tasks"][3]["answer"] = serde_json::json!({"kind": "integer", "value": 9}));
    assert!(
        p.iter()
            .any(|x| x == "scene_reveals_answer /tasks/3/scene/table"),
        "{p:?}"
    );
    let p = edit(|v| v["tasks"][3]["answer"]["value"] = 75.into());
    assert!(
        p.iter()
            .any(|x| x == "scene_reveals_answer /tasks/3/scene/table"),
        "{p:?}"
    );
    // A scene answer cannot target a solid.
    let p = edit(|v| v["tasks"][2]["answer"] = serde_json::json!({"kind": "scene", "goal": [1]}));
    assert!(
        p.iter().any(|x| x.starts_with("scene_answer_mismatch")),
        "{p:?}"
    );
}

#[test]
fn the_digest_ignores_formatting_and_the_view_keeps_the_table() {
    let a = solids_pack().expect("lab pack");
    let v: Value = serde_json::from_str(SOLIDS_PACK).expect("json");
    let b = Pack::parse(&serde_json::to_string_pretty(&v).expect("json")).expect("pack");
    assert_eq!(a.digest(), b.digest());
    let again = Pack::parse(&a.canonical_json()).expect("canonical reparses");
    assert_eq!(again.digest(), a.digest());
    let view = a.task(&tid("cone-volume")).expect("task").view(1);
    let s = serde_json::to_value(&view).expect("json");
    assert_eq!(s["scene"]["type"], "solid");
    assert_eq!(s["scene"]["shape"], "cone");
    assert_eq!(
        s["scene"]["table"]["rows"].as_array().map(Vec::len),
        Some(5)
    );
}

#[test]
fn live_readings_come_from_the_core() {
    let r = reading(&LabControls {
        shape: SolidKind::Cylinder,
        radius_cm: 2.5,
        height_cm: 4.0,
        slice_percent: 25.0,
    })
    .expect("reading");
    assert_eq!(r.measurements.volume_in_pi_cm3, 2.5 * 2.5 * 4.0);
    assert_eq!(r.table.rows.len(), 5);
    assert!(r.table.rows.iter().all(|row| row[1] == Cell::Number(6.25)));
}
