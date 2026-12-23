//! The local tutor in the web demo (stage 05ui): no model, no network. The request
//! context is built by `atlas_tutor::task_context` from the stored session snapshot and its
//! built-in pack (answers stay hidden), exactly as the desktop host builds it.

use atlas_tutor::contract::ValidatedOutput;
use atlas_tutor::local::{LocalSupport, local_support, run};
use atlas_tutor::policy::authorize;
use atlas_tutor::registry::{Group, Registry, SkillId, output_of};
use atlas_tutor::slots::{Slot, slot_for};
use atlas_tutor::task_context::{browsing_context, task_context};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

use super::{Res, WebError, builtin, parse, reply, restore_session};

/// Longest learner text (bytes), as on desktop.
pub const MAX_LEARNER_TEXT_BYTES: usize = 8 * 1024;

/// `tutorLocal` request.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LocalRequest {
    /// Skill.
    pub skill: SkillId,
    /// The session's pack (checked against the snapshot when given).
    #[serde(default)]
    pub pack_id: Option<String>,
    /// The core session snapshot as the web store keeps it; none means Browsing.
    #[serde(default)]
    pub session: Option<String>,
    /// The learner's words.
    #[serde(default)]
    pub learner_text: String,
}

/// What the local tutor answers (the `local` and `unavailable` routes of `tutor_ask`).
#[derive(Debug, Serialize)]
#[serde(tag = "route", rename_all = "snake_case")]
pub enum LocalReply {
    /// Answered on this device.
    Local {
        /// Skill.
        skill: SkillId,
        /// Validated output.
        output: ValidatedOutput,
    },
    /// Nothing can answer here.
    Unavailable {
        /// Reason code (docs/tutor.md, "Reason codes").
        code: &'static str,
    },
}

/// Answers a request with the local tutor.
pub fn local(r: LocalRequest) -> Res<LocalReply> {
    if r.learner_text.len() > MAX_LEARNER_TEXT_BYTES
        || r.learner_text
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err(WebError::invalid(
            "learner_text",
            "must be at most 8 KiB without control characters",
        ));
    }
    let built = match &r.session {
        Some(snapshot) => {
            let session = restore_session(snapshot)?;
            if r.pack_id
                .as_deref()
                .is_some_and(|p| p != session.pack().id.as_str())
            {
                return Err(WebError::invalid("pack_id", "does not match the session"));
            }
            let pack = builtin(session.pack().id.as_str(), session.pack().rev.0)?;
            task_context(&pack, &session, &r.learner_text)
        }
        None => browsing_context(&r.learner_text),
    };
    if let Err(b) = authorize(r.skill, built.activity) {
        return Ok(LocalReply::Unavailable { code: b.code() });
    }
    if let LocalSupport::Unavailable(_) = local_support(r.skill) {
        return Ok(LocalReply::Unavailable {
            code: "needs_model",
        });
    }
    Ok(match run(r.skill, built.activity, &built.context) {
        Ok(output) => LocalReply::Local {
            skill: r.skill,
            output,
        },
        Err(e) => LocalReply::Unavailable { code: e.code() },
    })
}

/// One skill for Settings > Skills (the UI fills `enabled` and overrides from its store).
#[derive(Debug, Serialize)]
pub struct SkillInfo {
    /// Skill ID.
    pub id: SkillId,
    /// Name.
    pub name: String,
    /// Group.
    pub group: Group,
    /// Switched on (always true here; the UI applies its switches).
    pub enabled: bool,
    /// Cannot be switched off (audit).
    pub locked_on: bool,
    /// The instruction in use (the shipped one).
    pub instruction: String,
    /// The shipped instruction.
    pub shipped_instruction: String,
    /// Never overridden here.
    pub overridden: bool,
    /// Locked: the card's check.
    pub check: String,
    /// Locked: the output type.
    pub output: &'static str,
    /// Locked: the payload keys of the output contract.
    pub payload_keys: Vec<String>,
    /// The local tutor can answer this skill.
    pub local: bool,
    /// Why not, when it cannot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_code: Option<&'static str>,
    /// The slot it would use with a model.
    pub slot: Slot,
}

/// The twenty skills of the registry.
pub fn skills() -> Vec<SkillInfo> {
    let registry = Registry::builtin();
    SkillId::ALL
        .iter()
        .map(|&id| {
            let card = registry.card(id);
            let output = output_of(id);
            let local = local_support(id) == LocalSupport::Available;
            SkillInfo {
                id,
                name: card.name.clone(),
                group: card.group(),
                enabled: true,
                locked_on: id == SkillId::Audit,
                instruction: card.instruction.clone(),
                shipped_instruction: card.instruction.clone(),
                overridden: false,
                check: card.check.clone(),
                output: output.as_str(),
                payload_keys: registry.payload_keys(output).to_vec(),
                local,
                local_code: (!local).then_some("needs_model"),
                slot: slot_for(id, false),
            }
        })
        .collect()
}

/// `{skill, pack_id?, session?, learner_text}` → `{"ok": {route: "local", skill, output} |
/// {route: "unavailable", code}}`.
#[wasm_bindgen(js_name = tutorLocal)]
pub fn js_tutor_local(request: &str) -> String {
    reply(parse(request).and_then(local))
}

/// `{"ok": SkillInfo[]}`.
#[wasm_bindgen(js_name = tutorSkills)]
pub fn js_tutor_skills() -> String {
    reply(Ok::<_, WebError>(skills()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn snapshot(mode: &str) -> String {
        let r: Value = serde_json::from_str(&crate::js_session_begin(
            &json!({"session_id": "s-1", "pack_id": "atlas.sine", "pack_rev": 1, "task_id": "highest-point", "mode": mode})
                .to_string(),
        ))
        .unwrap();
        r["ok"]["snapshot"].as_str().unwrap().to_owned()
    }

    fn ask(skill: &str, session: Option<String>) -> Value {
        let text = js_tutor_local(
            &json!({"skill": skill, "pack_id": "atlas.sine", "session": session, "learner_text": "help"})
                .to_string(),
        );
        serde_json::from_str(&text).unwrap()
    }

    #[test]
    fn tutor_local_answers_a_hint_from_the_snapshot_without_the_answer() {
        let r = ask("hint", Some(snapshot("guided")));
        assert_eq!(r["ok"]["route"], "local", "{r}");
        assert_eq!(r["ok"]["skill"], "hint");
    }

    #[test]
    fn tutor_local_refuses_exam_and_model_only_skills() {
        let r = ask("hint", Some(snapshot("exam")));
        assert_eq!(r["ok"]["route"], "unavailable");
        assert!(
            r["ok"]["code"]
                .as_str()
                .unwrap()
                .starts_with("blocked_mode_")
        );
        assert_eq!(ask("lesson", None)["ok"]["code"], "needs_model");
        let bad = ask("hint", Some("{}".into()));
        assert!(bad.get("err").is_some());
    }

    #[test]
    fn tutor_skills_lists_twenty_with_locked_parts() {
        let v: Value = serde_json::from_str(&js_tutor_skills()).unwrap();
        let list = v["ok"].as_array().unwrap();
        assert_eq!(list.len(), 20);
        let audit = list.iter().find(|s| s["id"] == "audit").unwrap();
        assert_eq!(audit["locked_on"], true);
        let hint = list.iter().find(|s| s["id"] == "hint").unwrap();
        assert_eq!(hint["local"], true);
        assert!(!hint["check"].as_str().unwrap().is_empty());
    }
}
