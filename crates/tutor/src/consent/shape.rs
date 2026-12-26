//! The JSON shape of each skill's payload, as the model is told it.

use crate::registry::SkillId;

/// A JSON shape of each payload, shown to the model.
pub fn shape_hint(skill: SkillId) -> &'static str {
    match skill {
        SkillId::Diagnose => {
            r#"{"evidence":[{"prerequisite":"id","attempt":"attempt id","status":"known|gap"}],"unknown":["id"],"prerequisites":["id"]}"#
        }
        SkillId::Curriculum => {
            r#"{"goal":"text","nodes":[{"id":"id","prerequisites":["earlier id"],"objective":"text","minutes":25,"template":"template id","exit_check":"text"}],"planned_minutes":0,"reserve_minutes":0,"final_test":"text"}"#
        }
        SkillId::Lesson => {
            r#"{"objective":"text","prediction":"text","worked_example":"text","practice":["text"],"exit_check":"text"}"#
        }
        SkillId::Adapt => {
            r#"{"base_version":1,"changes":[{"op":"add|remove","node":"id","minutes":10}],"reasons":["one per change"],"minutes_delta":0}"#
        }
        SkillId::Question => r#"{"question":"one question ending with ?"}"#,
        SkillId::Misconception => {
            r#"{"first_mismatch":1,"evidence":"text","next_step":"text"} (first_mismatch is the 1-based step, or null when steps are missing)"#
        }
        SkillId::Hint => r#"{"level":"attention|principle|example|solution","text":"text"}"#,
        SkillId::Teachback => {
            r#"{"criteria":[{"id":"criterion id","met":true,"quote":0}],"quotes":["exact words of the learner"],"follow_up":"text"}"#
        }
        SkillId::Visual => {
            r#"{"scene":"scene kind","variable":"parameter name","effect":"text","prediction":"text","alternative":"table"}"#
        }
        SkillId::Plot => {
            r#"{"kind":"scene kind","params":[0],"axis_units":{"x":"unit","y":"unit"},"checkpoints":[[0,0]]}"#
        }
        SkillId::Solid => {
            r#"{"kind":"cone|cylinder","radius_cm":2,"height_cm":3,"slice_fraction":0.5,"camera":{"yaw":0.4,"pitch":0.36},"fallback":"table"}"#
        }
        SkillId::Motion => {
            r#"{"duration_ms":9000,"keyframes":[{"t_ms":0,"label":"text"}],"pause_points":[0]}"#
        }
        SkillId::Simulation => {
            r#"{"model":"scene kind","inputs":[8,12],"units":{"x":"V","y":"A"},"assumptions":["text"],"trials":[[8,2],[12,3]]}"#
        }
        SkillId::Exercise => {
            r#"{"template":"template id","bounds":[{"param":"name","min":0,"max":1}],"skill":"skill id"}"#
        }
        SkillId::Exam => {
            r#"{"coverage":["objective"],"template_ids":["template id"],"transfer":"template id"}"#
        }
        SkillId::Review => {
            r#"{"skill_ids":["due skill"],"template_ids":["template id"],"deferred":["due skill"]}"#
        }
        SkillId::Transfer => {
            r#"{"goal":"text","limits":["text"],"inputs":["text"],"acceptance":["text"],"defense":"text"}"#
        }
        SkillId::Sources => {
            r#"{"fragments":[{"excerpt":"excerpt id","quote":"exact text","page":1}],"claims":[{"text":"text","fragment":0}],"gaps":["text"]}"#
        }
        SkillId::Audit => {
            r#"{"issues":[{"code":"code","fix":"text"}],"severity":"none|minor|critical","retest":"text"}"#
        }
        SkillId::Language => {
            r#"{"locale":"de","explanation":"text","terms":[{"term":"text","translation":"text"}],"check":"one question ending with ?"}"#
        }
    }
}
