//! Bindings of subjects, folders and goals (D-118; docs/ui-data.md, "Subjects, folders and
//! goals"): the list of skills, the states of a goal's steps and the checks of what is
//! saved. They fill the same `atlas_core::board::Board` as the native store, so the web demo
//! and the app agree. The web store keeps the folders, the places and the goals.

use std::collections::BTreeMap;
use std::sync::Arc;

use atlas_core::board::{Board, Goal, GoalRow, Home, SkillRow};
use atlas_core::firm::Answers;
use atlas_core::goals::GoalDraft;
use atlas_core::history::{GradedReview, ReviewAnswerRecord, misconception_events};
use atlas_core::model::{PackId, TaskId, UtcMillis};
use atlas_core::pack::Pack;
use atlas_core::places::{
    LocalDate, Place, PlaceError, PlaceFacts, Scope, Subject, check_folder, place_of,
};
use atlas_core::schedule::{Card, repair_targets};
use atlas_core::session::Session;
use serde::Deserialize;

use super::learning::{
    StoredReview, StoredRun, graded, known_packs, limit_items, sessions, withdrawn,
};
use super::{Res, WebError};

/// A topic as the web store keeps it.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThreadFact {
    /// Identifier.
    pub id: String,
    /// `lesson` or `own` (not read: only a lesson has a `topic`).
    #[serde(default)]
    pub kind: Option<String>,
    /// Built-in topic.
    #[serde(default)]
    pub topic: Option<String>,
    /// Subject; a word that is none reads as no choice.
    #[serde(default)]
    pub subject: Option<String>,
    /// Folder.
    #[serde(default)]
    pub folder_id: Option<String>,
}

/// A folder as the web store keeps it.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FolderFact {
    /// Identifier.
    pub id: String,
    /// Name (not read).
    #[serde(default)]
    pub name: Option<String>,
    /// Subject.
    pub subject: Subject,
    /// Day of the test. One that is no date says nothing.
    #[serde(default)]
    pub test_date: Option<String>,
    /// Creation time (not read).
    #[serde(default)]
    pub created_utc: Option<i64>,
}

/// `skillList`, and `goalView` with `goals`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacesRequest {
    /// Review states.
    #[serde(default)]
    pub reviews: Vec<StoredReview>,
    /// Session snapshots.
    #[serde(default)]
    pub sessions: Vec<String>,
    /// Review answers.
    #[serde(default)]
    pub review_answers: Vec<ReviewAnswerRecord>,
    /// Runs (not read: an exam answer lives in its review state).
    #[serde(default)]
    pub runs: Vec<StoredRun>,
    /// Generated packs the history names (their text).
    #[serde(default)]
    pub packs: Vec<String>,
    /// Topics, the one used last at the end.
    #[serde(default)]
    pub threads: Vec<ThreadFact>,
    /// Folders.
    #[serde(default)]
    pub folders: Vec<FolderFact>,
    /// Skills (`pack/task`) the learner took out of the review.
    #[serde(default)]
    pub withdrawn: Vec<String>,
    /// Goals.
    #[serde(default)]
    pub goals: Vec<GoalRow>,
    /// The learner's local midnight (default: the UTC midnight before `now`).
    #[serde(default)]
    pub day_start_utc: Option<i64>,
    /// Time, UTC milliseconds.
    pub now: i64,
}

/// The learner's data a board is filled from.
pub(crate) struct Facts<'a> {
    pub(crate) reviews: &'a [StoredReview],
    pub(crate) sessions: &'a [String],
    pub(crate) review_answers: &'a [ReviewAnswerRecord],
    pub(crate) packs: &'a [String],
    pub(crate) threads: &'a [ThreadFact],
    pub(crate) folders: &'a [FolderFact],
    pub(crate) withdrawn: &'a [String],
    pub(crate) day_start_utc: Option<i64>,
    pub(crate) now: i64,
}

/// A board with the history it was read from.
pub(crate) struct Loaded {
    pub(crate) board: Board,
    pub(crate) sessions: Vec<Session>,
    pub(crate) reviews: Vec<GradedReview>,
}

fn cards(stored: &[StoredReview]) -> Res<Vec<Card>> {
    limit_items("reviews", stored)?;
    let bad = || WebError::invalid("reviews", "a skill is not pack/task");
    stored
        .iter()
        .map(|s| {
            let (p, t) = s.skill.split_once('/').ok_or_else(bad)?;
            Ok(Card {
                pack: PackId::new(p).map_err(|_| bad())?,
                task: TaskId::new(t).map_err(|_| bad())?,
                state: s.memory.clone(),
            })
        })
        .collect()
}

/// The newest revision of each pack.
fn newest(packs: Vec<Pack>) -> Vec<Pack> {
    let mut latest: Vec<Pack> = Vec::new();
    for p in packs {
        match latest.iter_mut().find(|x| x.id() == p.id()) {
            Some(x) if x.rev() < p.rev() => *x = p,
            Some(_) => {}
            None => latest.push(p),
        }
    }
    latest
}

fn place(t: &ThreadFact, folders: &BTreeMap<&str, &FolderFact>) -> Place {
    let subject = t.subject.as_deref().and_then(Subject::parse);
    let folder = t.folder_id.as_deref().and_then(|id| folders.get(id));
    place_of(&PlaceFacts {
        chosen: subject.map(|s| (s, t.folder_id.as_deref())),
        folder: folder.map(|f| (f.subject, true)),
        label: None,
        topic: t.topic.as_deref(),
    })
}

/// Fills the board the way the native store does.
pub(crate) fn load(f: &Facts<'_>) -> Res<Loaded> {
    let now = UtcMillis(f.now);
    let day =
        atlas_core::schedule::day_start(f.day_start_utc.map(UtcMillis), now).ok_or_else(|| {
            WebError::invalid("day_start_utc", "must lie within the 26 hours before now")
        })?;
    limit_items("threads", f.threads)?;
    limit_items("folders", f.folders)?;
    let packs = known_packs(f.packs)?;
    let reviews = graded(&packs, f.review_answers)?;
    let sessions = sessions(f.sessions)?;
    let gone = withdrawn(f.withdrawn)?;
    let (cards, out) = gone.split(cards(f.reviews)?);
    let events = misconception_events(&sessions, &reviews, &gone);
    let packs = newest(packs);
    let refs: Vec<&Pack> = packs.iter().collect();
    let repairs = repair_targets(&events, &refs, &cards, &gone);
    let folders: BTreeMap<&str, &FolderFact> =
        f.folders.iter().map(|x| (x.id.as_str(), x)).collect();
    let mut homes: BTreeMap<String, Home> = BTreeMap::new();
    for t in f.threads {
        if let Some(topic) = &t.topic {
            let home = homes.entry(format!("atlas.{topic}")).or_default();
            home.add(t.id.clone());
        }
    }
    let test = |x: &FolderFact| {
        let date = LocalDate::parse(x.test_date.as_deref()?)?;
        Some((x.id.clone(), date))
    };
    Ok(Loaded {
        board: Board {
            now,
            day,
            cards,
            withdrawn: out,
            packs: packs
                .into_iter()
                .map(|p| (p.id().clone(), Arc::new(p)))
                .collect(),
            repairs,
            answers: Answers::read(&sessions, &reviews),
            homes,
            threads: f
                .threads
                .iter()
                .map(|t| (t.id.clone(), place(t, &folders)))
                .collect(),
            tests: f.folders.iter().filter_map(test).collect(),
        },
        sessions,
        reviews,
    })
}

/// Refuses a scope of a folder that is not there, as the native store does.
pub(crate) fn check_scope(scope: Option<&Scope>, folders: &[FolderFact]) -> Res<()> {
    match scope {
        Some(Scope::Folder { folder_id }) if !folders.iter().any(|f| &f.id == folder_id) => {
            Err(WebError::not_found("folder"))
        }
        _ => Ok(()),
    }
}

fn board_of(r: &PlacesRequest) -> Res<Board> {
    let loaded = load(&Facts {
        reviews: &r.reviews,
        sessions: &r.sessions,
        review_answers: &r.review_answers,
        packs: &r.packs,
        threads: &r.threads,
        folders: &r.folders,
        withdrawn: &r.withdrawn,
        day_start_utc: r.day_start_utc,
        now: r.now,
    })?;
    Ok(loaded.board)
}

/// Every skill with its place, firmness and the time it is offered.
pub fn skill_list(r: PlacesRequest) -> Res<Vec<SkillRow>> {
    Ok(board_of(&r)?.rows())
}

/// The goals with the state of every step.
pub fn goal_view(r: PlacesRequest) -> Res<Vec<Goal>> {
    limit_items("goals", &r.goals)?;
    let board = board_of(&r)?;
    let folders: BTreeMap<&str, Subject> = r
        .folders
        .iter()
        .map(|f| (f.id.as_str(), f.subject))
        .collect();
    let view = |mut g: GoalRow| {
        // A folder decides the subject; one that is not there is none.
        match g.folder_id.as_deref().map(|id| folders.get(id)) {
            Some(Some(s)) => g.subject = *s,
            _ => g.folder_id = None,
        }
        board.goal(g)
    };
    Ok(r.goals.into_iter().map(view).collect())
}

fn refused(e: PlaceError) -> WebError {
    WebError::invalid(e.field, e.reason)
}

/// Checks a route by the rule of `goal_save`: `null` or `invalid` with the field.
pub fn goal_check(draft: GoalDraft) -> Res<()> {
    draft.check().map_err(refused)
}

/// `folderCheck`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FolderCheck {
    /// Name.
    pub name: String,
    /// Subject.
    pub subject: Subject,
    /// Day of the test.
    pub test_date: Option<String>,
}

/// Checks a folder by the rule of `folder_save`: `null` or `invalid` with the field.
pub fn folder_check(r: FolderCheck) -> Res<()> {
    check_folder(&r.name, r.test_date.as_deref())
        .map(|_| ())
        .map_err(refused)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::learning::{self, QueueRequestWeb, parse_history};
    use atlas_core::review::DAY_MS;
    use serde_json::{Value, json};

    /// 2026-03-02, midnight UTC.
    const DAY: i64 = 1_772_409_600_000;
    const HOUR: i64 = 60 * 60 * 1000;

    /// The state of a skill first answered right `days` days ago, by the core's scheduler.
    fn card(skill: &str, days: i64) -> Value {
        let r = serde_json::from_value(json!({
            "grade": "first_try", "now": DAY + 9 * HOUR - days * DAY_MS,
        }));
        let state = learning::schedule_next(r.unwrap()).unwrap();
        json!({"skill": skill, "memory": state, "due_utc": 1, "last_attempt": "a"})
    }

    fn facts() -> Value {
        json!({
            "reviews": [card("atlas.sine/sine-30", 1), card("atlas.ohm/current", 1)],
            "threads": [
                {"id": "t-1", "kind": "lesson", "topic": "sine", "subject": "mathematics", "folder_id": "f-1"},
                {"id": "t-2", "kind": "lesson", "topic": "ohm", "subject": "math", "folder_id": null},
            ],
            "folders": [{"id": "f-1", "name": "Finals", "subject": "physics", "test_date": null, "created_utc": 1}],
            "day_start_utc": DAY,
            "now": DAY + 10 * HOUR,
        })
    }

    fn list(v: &Value) -> Vec<SkillRow> {
        skill_list(parse_history(&v.to_string()).unwrap()).unwrap()
    }

    fn queue(v: &Value, more: Value) -> Res<learning::QueueReply> {
        let mut v = v.clone();
        for (k, x) in more.as_object().unwrap() {
            v[k] = x.clone();
        }
        learning::review_queue(parse_history::<QueueRequestWeb>(&v.to_string())?)
    }

    fn names(q: &learning::QueueReply) -> Vec<&str> {
        q.items.iter().map(|i| i.item.pack.as_str()).collect()
    }

    #[test]
    fn skills_have_the_place_of_their_topic() {
        let rows = list(&facts());
        assert_eq!(rows.len(), 2, "the tasks of the test are real");
        let sine = &rows[0];
        // A folder decides the subject; an old word for one leaves the built-in subject.
        assert_eq!(
            (sine.subject, sine.folder_id.as_deref()),
            (Subject::Physics, Some("f-1"))
        );
        assert_eq!(sine.thread_id.as_deref(), Some("t-1"));
        assert_eq!(
            (rows[1].subject, &rows[1].folder_id),
            (Subject::Physics, &None)
        );
        assert!(
            skill_list(parse_history(&json!({"now": DAY}).to_string()).unwrap())
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn a_test_brings_the_skills_of_its_folder_back_and_the_queue_agrees() {
        let mut v = facts();
        let quiet = queue(&v, json!({})).unwrap();
        let before = list(&v);
        assert_eq!(names(&quiet).contains(&"atlas.sine"), before[0].due);
        v["folders"][0]["test_date"] = json!("2026-03-03");
        assert!(list(&v)[0].due);
        assert_eq!(list(&v)[1], before[1], "only its folder");
        assert!(names(&queue(&v, json!({})).unwrap()).contains(&"atlas.sine"));
        // Nonsense for a date is no date.
        v["folders"][0]["test_date"] = json!("soon");
        assert_eq!(list(&v), before);
    }

    #[test]
    fn scope_and_ahead_follow_the_core() {
        let v = facts();
        let folder = json!({"kind": "folder", "folder_id": "f-1"});
        for ahead in [false, true] {
            let all = queue(&v, json!({"ahead": ahead})).unwrap();
            let some = queue(&v, json!({"ahead": ahead, "scope": folder})).unwrap();
            assert!(names(&some).iter().all(|p| *p == "atlas.sine"));
            let of_all = names(&all).iter().filter(|p| **p == "atlas.sine").count();
            assert_eq!(names(&some).len(), of_all);
        }
        let due = queue(&v, json!({})).unwrap().items.len();
        assert_eq!(
            due + queue(&v, json!({"ahead": true})).unwrap().items.len(),
            2
        );
        let none = json!({"scope": {"kind": "folder", "folder_id": "f-9"}});
        assert!(queue(&v, none).is_err());
        assert!(queue(&v, json!({"scope": {"kind": "subject", "subject": "law"}})).is_err());
    }

    #[test]
    fn goals_get_their_states() {
        let step = |id: &str, requires: Value, known: bool, thread: Value| {
            json!({"id": id, "title": id, "about": "", "minutes": 20, "requires": requires,
                   "known": known, "thread_id": thread})
        };
        let mut v = facts();
        v["goals"] = json!([{"id": "g-1", "name": "G", "about": "", "subject": "history",
            "folder_id": "f-9", "created_utc": 1, "steps": [
                step("a", json!([]), true, Value::Null),
                step("b", json!(["a"]), false, json!("t-9")),
                step("c", json!(["b"]), false, Value::Null)]}]);
        let goals = goal_view(parse_history(&v.to_string()).unwrap()).unwrap();
        let g = serde_json::to_value(&goals[0]).unwrap();
        let states: Vec<&Value> = g["steps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| &s["state"])
            .collect();
        assert_eq!(states, ["settled", "next", "planned"]);
        assert_eq!(g["reason"], "order");
        // The topic and the folder are not here.
        assert_eq!(
            (&g["steps"][1]["thread_id"], &g["folder_id"]),
            (&Value::Null, &Value::Null)
        );
    }

    #[test]
    fn what_is_saved_is_checked_by_the_core() {
        let folder = |name: &str, date: Value| {
            let v = json!({"name": name, "subject": "physics", "test_date": date});
            folder_check(serde_json::from_value(v).unwrap())
        };
        assert!(folder(&"x".repeat(60), Value::Null).is_ok());
        assert!(folder("Finals", json!("2028-02-29")).is_ok());
        assert!(folder(&"x".repeat(61), Value::Null).is_err());
        assert!(folder("Finals", json!("2027-02-29")).is_err());
        let goal = |n: usize| {
            let steps: Vec<Value> = (0..n)
                .map(|i| json!({"id": format!("s{i}"), "title": "S", "about": "", "minutes": 20, "requires": []}))
                .collect();
            let v = json!({"name": "G", "about": "", "subject": "other", "steps": steps});
            goal_check(serde_json::from_value(v).unwrap())
        };
        assert!(goal(12).is_ok());
        assert!(goal(13).is_err());
        assert!(goal(0).is_err());
    }
}
