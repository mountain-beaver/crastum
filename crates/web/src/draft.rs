//! Development bindings for the draft lesson of schema 3 (tutor pedagogy, phase S).
//! Compiled only with the `draft-lesson` feature: the web demo and the desktop host do
//! not read schema 3, and a normal build contains neither this module nor the draft
//! pack. Stateless like the other bindings: the page keeps the snapshots, in a storage
//! key of its own, and every transition is computed here by the core.

use super::{Res, WebError, attempt_id_for, seed_for};
use atlas_core::answer::Answer;
use atlas_core::model::{ClientEventId, Mode, SessionId, TaskId, UtcMillis};
use atlas_core::pack::family::{ParamValue, Purpose, Role, Seen};
use atlas_core::pack::{CheckOptions, Pack};
use atlas_core::params::Params;
use atlas_core::pedagogy::episode::Leave;
use atlas_core::pedagogy::next_step::{Lesson, Record, lesson};
use atlas_core::review::Grade;
use atlas_core::scene::SceneState;
use atlas_core::session::{Session, Show};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use std::sync::OnceLock;

/// The draft pack: the fixture the core tests check, read through the core.
const DRAFT: &str = include_str!("../../../packs/fixtures/sine-v3-draft.json");

fn pack() -> Res<&'static Pack> {
    static PACK: OnceLock<Result<Pack, String>> = OnceLock::new();
    PACK.get_or_init(|| Pack::parse_with(DRAFT, &CheckOptions::AUTHORED).map_err(|e| e.to_string()))
        .as_ref()
        .map_err(|_| WebError::corrupt("draft pack"))
}

fn restore(snapshot: &str) -> Res<Session> {
    let s: Session =
        serde_json::from_str(snapshot).map_err(|_| WebError::corrupt("session snapshot"))?;
    s.verify_against(pack()?)
        .map_err(|_| WebError::corrupt("session does not match the draft pack"))?;
    Ok(s)
}

/// A session of the draft lesson as the page sees it.
#[derive(Debug, Serialize)]
pub struct Reply {
    /// The core snapshot (opaque JSON text).
    pub snapshot: String,
    /// `SessionView`.
    pub view: Value,
    /// `TaskView`.
    pub task: Value,
    /// The evidence category of the finished episode; `null` while it is open, for a
    /// formative task and for a skipped one.
    pub grade: Option<Grade>,
    /// The steps of the explanation of a tested prediction.
    pub explanation: Value,
}

fn value<T: Serialize>(v: T, what: &'static str) -> Res<Value> {
    serde_json::to_value(v).map_err(|_| WebError::corrupt(what))
}

fn reply(s: &Session) -> Res<Reply> {
    Ok(Reply {
        snapshot: serde_json::to_string(s).map_err(|_| WebError::corrupt("session"))?,
        view: value(s.view(), "session")?,
        task: value(pack()?.with_varies(s.task_view()), "session")?,
        grade: Grade::of_outcome(s),
        explanation: value(s.explanation(), "session")?,
    })
}

/// The identity of the draft pack.
pub fn summary(_: Value) -> Res<Value> {
    let p = pack()?;
    Ok(serde_json::json!({
        "id": p.id().as_str(),
        "rev": p.rev().0,
        "title": p.title(),
        "digest": p.digest(),
    }))
}

/// `{ sessions }`: the stored snapshots of the lesson, oldest first.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CourseRequest {
    /// Session snapshots.
    pub sessions: Vec<String>,
}

/// The course of the lesson after what the learner did.
pub fn course(r: CourseRequest) -> Res<Lesson> {
    let p = pack()?;
    let history = r
        .sessions
        .iter()
        .map(|s| restore(s).map(|s| Record::of(&s)))
        .collect::<Res<Vec<Record>>>()?;
    Ok(lesson(p, &history, &Params::PILOT))
}

/// `{ session_id, task_id, mode }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BeginRequest {
    /// New session identifier.
    pub session_id: SessionId,
    /// A task of the draft pack or an instance of one of its families.
    pub task_id: TaskId,
    /// Learning mode.
    pub mode: Mode,
}

/// Starts a session on a task or an instance of the draft pack.
pub fn begin(r: BeginRequest) -> Res<Reply> {
    let seed = seed_for(None, r.session_id.as_str());
    let s = Session::begin(r.session_id, pack()?, &r.task_id, r.mode, seed)
        .map_err(WebError::session)?;
    reply(&s)
}

/// `{ snapshot }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SnapshotRequest {
    /// The stored snapshot.
    pub snapshot: String,
}

/// Reopens a stored session.
pub fn open(r: SnapshotRequest) -> Res<Reply> {
    reply(&restore(&r.snapshot)?)
}

/// `{ snapshot, client_event, answer, now }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubmitRequest {
    /// The stored snapshot.
    pub snapshot: String,
    /// One event per submission.
    pub client_event: ClientEventId,
    /// The answer in its wire form.
    pub answer: Answer,
    /// Time, UTC milliseconds.
    pub now: i64,
}

/// A graded submission.
#[derive(Debug, Serialize)]
pub struct SubmitReply {
    /// The session after it.
    #[serde(flatten)]
    pub session: Reply,
    /// The core receipt.
    pub receipt: Value,
    /// True when the event was already recorded with this answer.
    pub replayed: bool,
}

/// Grades and records a submission.
pub fn submit(r: SubmitRequest) -> Res<SubmitReply> {
    let mut s = restore(&r.snapshot)?;
    let attempt = attempt_id_for(s.id(), &r.client_event);
    let sub = s
        .submit(r.client_event, r.answer, attempt, UtcMillis(r.now))
        .map_err(WebError::session)?;
    Ok(SubmitReply {
        receipt: value(&sub.receipt, "receipt")?,
        replayed: sub.replayed,
        session: reply(&s)?,
    })
}

/// `{ snapshot, client_event, now }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventRequest {
    /// The stored snapshot.
    pub snapshot: String,
    /// One event per request.
    pub client_event: ClientEventId,
    /// Time, UTC milliseconds.
    pub now: i64,
}

/// A level of help with the session that recorded it.
#[derive(Debug, Serialize)]
pub struct HelpReply {
    /// The session after it.
    #[serde(flatten)]
    pub session: Reply,
    /// The core `Help`.
    pub help: Value,
}

/// The next level of the ladder, recorded before it is shown. There is no exam or
/// reserve check in the development slice, so the context is never protected here; the
/// mode of the session itself is still obeyed by the core.
pub fn hint(r: EventRequest) -> Res<HelpReply> {
    let mut s = restore(&r.snapshot)?;
    let help = s
        .hint(r.client_event, UtcMillis(r.now), false)
        .map_err(WebError::session)?;
    Ok(HelpReply {
        help: value(&help, "hint")?,
        session: reply(&s)?,
    })
}

/// The learner asked for the solution: the session waits for the confirmation.
pub fn solution_offer(r: SnapshotRequest) -> Res<Reply> {
    let mut s = restore(&r.snapshot)?;
    s.offer_solution(false).map_err(WebError::session)?;
    reply(&s)
}

/// The learner declined the offered solution.
pub fn solution_decline(r: SnapshotRequest) -> Res<Reply> {
    let mut s = restore(&r.snapshot)?;
    s.decline_solution();
    reply(&s)
}

/// The one confirmation of an offered solution.
pub fn solution_confirm(r: EventRequest) -> Res<HelpReply> {
    let mut s = restore(&r.snapshot)?;
    let help = s
        .confirm_solution(r.client_event, UtcMillis(r.now), false)
        .map_err(WebError::session)?;
    Ok(HelpReply {
        help: value(&help, "hint")?,
        session: reply(&s)?,
    })
}

/// `{ snapshot, client_event, state?, now }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObserveRequest {
    /// The stored snapshot.
    pub snapshot: String,
    /// One event per request.
    pub client_event: ClientEventId,
    /// Where the model is; absent for "I've compared them".
    #[serde(default)]
    pub state: Option<SceneState>,
    /// Time, UTC milliseconds.
    pub now: i64,
}

/// The session after an observation request.
#[derive(Debug, Serialize)]
pub struct ObserveReply {
    /// The session.
    #[serde(flatten)]
    pub session: Reply,
    /// Whether the prediction counts as tested now.
    pub observed: bool,
}

/// The learner tested a committed prediction on the model.
pub fn observe(r: ObserveRequest) -> Res<ObserveReply> {
    let mut s = restore(&r.snapshot)?;
    let observed = s
        .observe(r.client_event, r.state.as_ref(), UtcMillis(r.now))
        .map_err(WebError::session)?;
    Ok(ObserveReply {
        observed,
        session: reply(&s)?,
    })
}

/// `{ snapshot, client_event, how, now }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CloseRequest {
    /// The stored snapshot.
    pub snapshot: String,
    /// One event per request.
    pub client_event: ClientEventId,
    /// "skip" or "abandon".
    pub how: Leave,
    /// Time, UTC milliseconds.
    pub now: i64,
}

/// The learner passed over an unfinished task.
pub fn close(r: CloseRequest) -> Res<Reply> {
    let mut s = restore(&r.snapshot)?;
    s.close(r.client_event, r.how, UtcMillis(r.now))
        .map_err(WebError::session)?;
    reply(&s)
}

/// `{ family, sessions, avoid }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PracticeRequest {
    /// A practice family of the draft pack.
    pub family: String,
    /// The stored snapshots of the lesson, oldest first.
    pub sessions: Vec<String>,
    /// Parameter values the learner was already shown the outcome of (a conversation
    /// named them): an instance built on one of them is passed over.
    #[serde(default)]
    pub avoid: Vec<i64>,
}

/// The instance picked for practice.
#[derive(Debug, Serialize)]
pub struct Practice {
    /// Its identifier; `None` when every instance was shown or is to be avoided.
    pub task: Option<TaskId>,
}

/// A fresh instance of a practice family: the core's own pick (`Pack::pick_instance`)
/// among the instances the learner has not been shown, minus the ones whose parameters
/// were already disclosed elsewhere. Only practice families are served: the primary
/// form is the course's to give, and nothing here reaches a reserve task.
pub fn practice(r: PracticeRequest) -> Res<Practice> {
    let p = pack()?;
    let family = p
        .family(&r.family)
        .filter(|f| f.meta.role == Role::Practice)
        .ok_or_else(|| WebError::corrupt("practice family"))?;
    let mut instances: BTreeSet<TaskId> = BTreeSet::new();
    for s in &r.sessions {
        let id = restore(s)?.task_id().clone();
        if p.resolve(&id)
            .and_then(|t| t.instance())
            .is_some_and(|i| i.family == family.id)
        {
            instances.insert(id);
        }
    }
    let keys: BTreeSet<String> = instances
        .iter()
        .filter_map(|id| p.resolve(id).and_then(|t| t.instance()))
        .map(|i| i.variant_key.clone())
        .collect();
    let disclosed = |v: &ParamValue| match v {
        ParamValue::Int(x) => r.avoid.contains(x),
        ParamValue::List(xs) => xs.iter().any(|x| r.avoid.contains(x)),
    };
    // Passed-over instances count as shown for this pick only; nothing is recorded.
    let mut passed = instances.clone();
    loop {
        let seen = Seen {
            instances: &passed,
            keys: &keys,
        };
        let Some(t) = p.pick_instance(&family.id, seen, Purpose::Lesson, Params::PILOT.held_keys)
        else {
            return Ok(Practice { task: None });
        };
        if t.instance()
            .is_some_and(|i| i.params.values().any(disclosed))
        {
            passed.insert(t.id.clone());
        } else {
            return Ok(Practice {
                task: Some(t.id.clone()),
            });
        }
    }
}

/// `{ snapshot, at?, show? }`
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoardRequest {
    /// The stored snapshot.
    pub snapshot: String,
    /// Where the learner moved the model.
    #[serde(default)]
    pub at: Option<Vec<f64>>,
    /// The explanation whose states are marked.
    #[serde(default)]
    pub show: Option<Show>,
}

/// What the page may draw of the scene of the session now: `null` without a scene.
pub fn board(r: BoardRequest) -> Res<Value> {
    let s = restore(&r.snapshot)?;
    value(s.board(r.at.as_deref(), r.show), "board")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn snap(r: &Reply) -> String {
        r.snapshot.clone()
    }

    fn start(task: &str) -> Reply {
        begin(BeginRequest {
            session_id: SessionId::new(format!("draft-{task}")).unwrap(),
            task_id: TaskId::new(task).unwrap(),
            mode: Mode::Guided,
        })
        .unwrap()
    }

    fn ev(s: &str) -> ClientEventId {
        ClientEventId::new(s).unwrap()
    }

    #[test]
    fn the_course_and_a_prediction_through_the_bindings() {
        assert_eq!(summary(Value::Null).unwrap()["id"], "atlas.sine.v3-draft");
        let c = value(course(CourseRequest { sessions: vec![] }).unwrap(), "c").unwrap();
        assert_eq!(c["current"], 0);
        assert_eq!(c["steps"][0]["task"], "explore-circle");

        let r = start("predict-125");
        assert!(r.task["scene"].is_null());
        assert_eq!(r.view["prediction"]["graded"], false);
        let b = board(BoardRequest {
            snapshot: snap(&r),
            at: Some(vec![125.0]),
            show: None,
        })
        .unwrap();
        assert_eq!(b["params"][0]["value"], 55);
        assert!(b.get("readout").is_none());

        let sub = submit(SubmitRequest {
            snapshot: snap(&r),
            client_event: ev("e1"),
            answer: Answer::Key {
                key: "higher".into(),
            },
            now: 5,
        })
        .unwrap();
        assert_eq!(sub.receipt["correct"], Value::Null);
        assert_eq!(sub.session.grade, None);
        let b = board(BoardRequest {
            snapshot: snap(&sub.session),
            at: Some(vec![125.0]),
            show: None,
        })
        .unwrap();
        assert_eq!(b["params"][0]["value"], 125);
        let o = observe(ObserveRequest {
            snapshot: snap(&sub.session),
            client_event: ev("o1"),
            state: Some(
                SceneState::from_f64(atlas_core::scene::SceneKind::UnitCircle, &[125.0]).unwrap(),
            ),
            now: 6,
        })
        .unwrap();
        assert!(o.observed);
        assert_eq!(o.session.view["prediction"]["correct"], false);
        assert_eq!(o.session.explanation.as_array().unwrap().len(), 4);
        // The course moves on from a finished step.
        let first = start("explore-circle");
        let skipped = close(CloseRequest {
            snapshot: snap(&first),
            client_event: ev("c1"),
            how: Leave::Skip,
            now: 7,
        })
        .unwrap();
        let c = course(CourseRequest {
            sessions: vec![snap(&skipped), snap(&o.session)],
        })
        .unwrap();
        assert_eq!(c.current, Some(2));
        // A snapshot of another pack is refused.
        let other = json!({"snapshot": "{}"});
        assert!(open(serde_json::from_value(other).unwrap()).is_err());
    }

    #[test]
    fn practice_gives_a_fresh_instance_and_passes_over_disclosed_values() {
        let pick = |sessions: Vec<String>, avoid: Vec<i64>| {
            practice(PracticeRequest {
                family: "signed-height.sign".into(),
                sessions,
                avoid,
            })
            .unwrap()
            .task
        };
        let angle = |id: &TaskId| -> i64 {
            match pack()
                .unwrap()
                .resolve(id)
                .unwrap()
                .instance()
                .unwrap()
                .params["angle"]
            {
                ParamValue::Int(a) => a,
                ParamValue::List(_) => unreachable!(),
            }
        };
        let first = pick(vec![], vec![]).unwrap();
        // Every value of the family but one is disclosed: the pick is that one.
        let all: Vec<i64> = pack()
            .unwrap()
            .instances_of("signed-height.sign")
            .map(|t| angle(&t.id))
            .collect();
        assert_eq!(all.len(), 24);
        let avoid: Vec<i64> = all.iter().copied().filter(|a| *a != 245).collect();
        let only = pick(vec![], avoid.clone()).unwrap();
        assert_eq!(angle(&only), 245);
        // An instance that was opened is not given again; with the rest disclosed none is left.
        let opened = begin(BeginRequest {
            session_id: SessionId::new("draft-practice").unwrap(),
            task_id: only.clone(),
            mode: Mode::Guided,
        })
        .unwrap();
        assert_eq!(pick(vec![snap(&opened)], avoid), None);
        let next = pick(vec![snap(&opened)], vec![angle(&first)]).unwrap();
        assert_ne!(next, only);
        assert_ne!(angle(&next), angle(&first));
        // The primary form and unknown families are not served here.
        for family in ["signed-height.order", "nope"] {
            assert!(
                practice(PracticeRequest {
                    family: family.into(),
                    sessions: vec![],
                    avoid: vec![],
                })
                .is_err()
            );
        }
    }
}
