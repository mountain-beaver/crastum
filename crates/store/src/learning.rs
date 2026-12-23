//! Packs, learning sessions and attempts, assessment runs and the plan book. Every
//! snapshot is an `atlas-core` value: it is re-validated by the core on every load
//! (`Session`, `AssessmentRun` and `PlanBook` deserialize through their checks) and a
//! session is verified against its exact pack before any input is accepted.

use std::collections::BTreeSet;

use atlas_core::answer::Answer;
use atlas_core::assessment::{AssessmentKind, AssessmentResult, AssessmentRun, items_from_pack};
use atlas_core::digest::sha256_hex;
use atlas_core::evidence::{AnswerEvidence, evidence_digest};
use atlas_core::history::session_review;
use atlas_core::model::{
    AttemptId, ClientEventId, Mode, NodeId, PackId, Revision, RunId, SessionId, TaskId, UtcMillis,
};
use atlas_core::pack::{Pack, TaskView};
use atlas_core::plan::{self, PlanBook, PlanNode, PlanRev, Proposal, StudyConstraints};
use atlas_core::review::ReviewState;
use atlas_core::scene::SceneState;
use atlas_core::schedule::Fsrs;
use atlas_core::session::{Help, Receipt, Session, SessionView};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::Value;

use crate::model::{self, MessageKind, MessageStatus, NewMessage, RunStatus, ThreadSummary};
use crate::threads::{self, require_thread};
use crate::{FailPoint, Store, StoreError};

/// A session as the view opens it: its state and the task as shown.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SessionOpened {
    /// Thread.
    pub thread_id: String,
    /// The session state for the view (no answer key).
    pub view: SessionView,
    /// The task as shown: title, prompt, scene with table, input, sources.
    pub task: TaskView,
}

/// The result of a submission.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SubmitOutcome {
    /// The receipt (correctness withheld in an exam).
    pub receipt: Receipt,
    /// True when this was a repeated delivery of an already committed event: nothing new
    /// was recorded and the original receipt is returned.
    pub replayed: bool,
    /// The next unfinished task of the pack after a solved one.
    pub next: Option<TaskId>,
}

fn corrupt(detail: &'static str) -> StoreError {
    StoreError::Corrupt { detail }
}

/// Stores a pack by ID and revision. The same pack again is a no-op; another digest at the
/// same revision is a conflict (reference DATA.md).
pub(crate) fn put_pack(c: &Connection, pack: &Pack) -> Result<bool, StoreError> {
    let existing: Option<String> = c
        .query_row(
            "SELECT digest FROM pack WHERE id=?1 AND rev=?2",
            params![pack.id().as_str(), pack.rev().0],
            |r| r.get(0),
        )
        .optional()?;
    match existing {
        Some(d) if d == pack.digest() => Ok(false),
        Some(_) => Err(StoreError::Conflict {
            detail: "another pack is stored with this identifier and revision",
        }),
        None => {
            c.execute(
                "INSERT INTO pack(id, rev, digest, body) VALUES(?1,?2,?3,?4)",
                params![
                    pack.id().as_str(),
                    pack.rev().0,
                    pack.digest(),
                    pack.canonical_json()
                ],
            )?;
            Ok(true)
        }
    }
}

/// Loads a stored pack and checks that its body still has the stored digest.
pub(crate) fn load_pack(c: &Connection, id: &str, rev: u32) -> Result<Pack, StoreError> {
    let (digest, body): (String, String) = c
        .query_row(
            "SELECT digest, body FROM pack WHERE id=?1 AND rev=?2",
            params![id, rev],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or(StoreError::NotFound { what: "pack" })?;
    let pack = Pack::parse(&body).map_err(|_| corrupt("a stored pack does not validate"))?;
    if pack.digest() != digest {
        return Err(corrupt("a stored pack does not match its digest"));
    }
    Ok(pack)
}

/// A stored session, re-validated by the core and verified against its pack.
pub(crate) struct LoadedSession {
    pub(crate) session: Session,
    pub(crate) thread_id: String,
    pub(crate) pack: Pack,
    pub(crate) started_utc: i64,
}

pub(crate) fn load_session(c: &Connection, id: &str) -> Result<LoadedSession, StoreError> {
    let (thread_id, pack_id, rev, task, mode, snapshot, started_utc): (
        String,
        String,
        u32,
        String,
        String,
        String,
        i64,
    ) = c
        .query_row(
            "SELECT thread_id, pack_id, rev, task, mode, snapshot, started_utc FROM session WHERE id=?1",
            [id],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            },
        )
        .optional()?
        .ok_or(StoreError::NotFound { what: "session" })?;
    // Deserializing runs the core's snapshot checks (ordinals, digests, recomputed grading).
    let session: Session = serde_json::from_str(&snapshot)
        .map_err(|_| corrupt("a session snapshot failed validation"))?;
    let mode_name = serde_json::to_value(session.mode())
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default();
    if session.id().as_str() != id
        || session.pack().id.as_str() != pack_id
        || session.pack().rev.0 != rev
        || session.task_id().as_str() != task
        || mode_name != mode
    {
        return Err(corrupt("a session row differs from its snapshot"));
    }
    let pack = load_pack(c, &pack_id, rev)?;
    session
        .verify_against(&pack)
        .map_err(|_| corrupt("a session does not match its pack"))?;
    Ok(LoadedSession {
        session,
        thread_id,
        pack,
        started_utc,
    })
}

fn mode_str(m: Mode) -> &'static str {
    match m {
        Mode::Guided => "guided",
        Mode::Solo => "solo",
        Mode::Review => "review",
        Mode::Exam => "exam",
    }
}

fn snapshot(s: &Session) -> Result<String, StoreError> {
    serde_json::to_string(s).map_err(|_| StoreError::WriteFailed)
}

/// Inserts a new session row from a snapshot.
pub(crate) fn insert_session(
    c: &Connection,
    thread_id: &str,
    s: &Session,
    started_utc: i64,
) -> Result<(), StoreError> {
    c.execute(
        "INSERT INTO session(id, thread_id, pack_id, rev, task, mode, snapshot, hints, seq, phase, started_utc)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
        params![
            s.id().as_str(),
            thread_id,
            s.pack().id.as_str(),
            s.pack().rev.0,
            s.task_id().as_str(),
            mode_str(s.mode()),
            snapshot(s)?,
            s.hints().len() as i64,
            i64::try_from(s.view().draft_seq).unwrap_or(i64::MAX),
            if s.is_solved() { "solved" } else { "ready" },
            started_utc
        ],
    )?;
    Ok(())
}

pub(crate) fn update_session(c: &Connection, s: &Session) -> Result<(), StoreError> {
    c.execute(
        "UPDATE session SET snapshot=?2, hints=?3, seq=?4, phase=?5 WHERE id=?1",
        params![
            s.id().as_str(),
            snapshot(s)?,
            s.hints().len() as i64,
            i64::try_from(s.view().draft_seq).unwrap_or(i64::MAX),
            if s.is_solved() { "solved" } else { "ready" }
        ],
    )?;
    Ok(())
}

/// The attempt ID is derived from the session and the client event, so a repeated
/// delivery of one event can never create a second attempt under another ID.
pub(crate) fn attempt_id_for(session: &SessionId, event: &ClientEventId) -> AttemptId {
    let digest = sha256_hex(format!("{}\n{}", session.as_str(), event.as_str()).as_bytes());
    // 2 + 40 hex characters: inside the 64-byte ID rule.
    AttemptId::new(format!("a-{}", &digest[..40])).unwrap_or_else(|_| unreachable_id())
}

fn unreachable_id() -> AttemptId {
    // "a-" followed by hex always satisfies the ID rule; this fallback is never used.
    AttemptId::new("a-invalid").expect("static id is valid")
}

/// Writes the attempt and its submission row for attempt `index` of `s` (receipt as
/// recomputed by the core through a replay), plus the review update when the attempt ends
/// the task and `update_review` is set (a restore brings its own review memory).
pub(crate) fn record_attempt(
    c: &Connection,
    s: &Session,
    index: usize,
    update_review: bool,
    fault: impl Fn(FailPoint) -> Result<(), StoreError>,
) -> Result<Receipt, StoreError> {
    let a = &s.attempts()[index];
    // A restore may bring back the session of an attempt that outlived its deleted thread
    // (its review card refers to it): that row, which no answer owns, becomes the session's.
    // Any other attempt with this identifier still is a conflict.
    let adopt = if update_review {
        ""
    } else {
        "ON CONFLICT(id) DO UPDATE SET pack_id=excluded.pack_id, rev=excluded.rev,
           task=excluded.task, mode=excluded.mode, state_json=excluded.state_json,
           correct=excluded.correct, hints=excluded.hints, submitted_utc=excluded.submitted_utc
         WHERE NOT EXISTS(SELECT 1 FROM submission WHERE attempt_id=excluded.id)
           AND NOT EXISTS(SELECT 1 FROM review_answer WHERE attempt_id=excluded.id)"
    };
    let written = c.execute(
        &format!(
            "INSERT INTO attempt(id, pack_id, rev, task, mode, state_json, correct, hints, submitted_utc)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9) {adopt}"
        ),
        params![
            a.id.as_str(),
            s.pack().id.as_str(),
            s.pack().rev.0,
            s.task_id().as_str(),
            serde_json::to_value(a.mode)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .unwrap_or_default(),
            serde_json::to_string(&a.answer).map_err(|_| StoreError::WriteFailed)?,
            i64::from(a.correct),
            i64::from(a.hints),
            a.submitted_utc.0
        ],
    )?;
    if written == 0 {
        return Err(StoreError::Conflict {
            detail: "another answer has this attempt identifier",
        });
    }
    fault(FailPoint::AttemptInserted)?;
    // The core returns the original receipt for a repeated event: the canonical receipt.
    let mut probe = s.clone();
    let receipt = probe
        .submit(
            a.client_event.clone(),
            a.answer.clone(),
            a.id.clone(),
            a.submitted_utc,
        )?
        .receipt;
    c.execute(
        "INSERT INTO submission(attempt_id, session_id, client_event, payload_digest, result_json)
         VALUES(?1,?2,?3,?4,?5)",
        params![
            a.id.as_str(),
            s.id().as_str(),
            a.client_event.as_str(),
            a.answer_digest,
            serde_json::to_string(&receipt).map_err(|_| StoreError::WriteFailed)?
        ],
    )?;
    // Review memory moves once per task outcome: when the attempt ends the task. Which
    // attempt ends it, the grade and whether a card is created at all are the core's
    // `session_review`, the same rule the web store calls (stage 04, FSRS; WP-01).
    // `session_review` looks at the last attempt, so an earlier index never moves the memory
    // (the live path always passes the last one).
    if update_review && index + 1 == s.attempts().len() {
        let skill = format!("{}/{}", s.pack().id.as_str(), s.task_id().as_str());
        let previous: Option<ReviewState> = c
            .query_row(
                "SELECT memory_json FROM review WHERE skill=?1",
                [&skill],
                |r| r.get::<_, String>(0),
            )
            .optional()?
            .map(|m| serde_json::from_str(&m).map_err(|_| corrupt("a review state does not parse")))
            .transpose()?;
        if let Some(next) = session_review(&Fsrs::default(), s, previous.as_ref()) {
            c.execute(
                "INSERT INTO review(skill, due_utc, memory_json, last_attempt) VALUES(?1,?2,?3,?4)
                 ON CONFLICT(skill) DO UPDATE SET due_utc=excluded.due_utc,
                   memory_json=excluded.memory_json, last_attempt=excluded.last_attempt",
                params![
                    skill,
                    next.due_utc.0,
                    serde_json::to_string(&next).map_err(|_| StoreError::WriteFailed)?,
                    a.id.as_str()
                ],
            )?;
        }
    }
    Ok(receipt)
}

/// A stored assessment run, re-validated by the core.
pub(crate) struct LoadedRun {
    pub(crate) run: AssessmentRun,
    pub(crate) thread_id: Option<String>,
    pub(crate) session_id: Option<String>,
    pub(crate) pack: Option<(String, u32)>,
    pub(crate) updated_utc: i64,
}

pub(crate) fn load_run(c: &Connection, id: &str) -> Result<LoadedRun, StoreError> {
    let row: (Option<String>, Option<String>, Option<String>, Option<u32>, String, i64) = c
        .query_row(
            "SELECT thread_id, session_id, pack_id, rev, state_json, updated_utc FROM assessment_run WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .optional()?
        .ok_or(StoreError::NotFound { what: "assessment run" })?;
    let (thread_id, session_id, pack_id, rev, state, updated_utc) = row;
    let run: AssessmentRun = serde_json::from_str(&state)
        .map_err(|_| corrupt("an assessment snapshot failed validation"))?;
    if run.id().as_str() != id {
        return Err(corrupt("an assessment row differs from its snapshot"));
    }
    Ok(LoadedRun {
        run,
        thread_id,
        session_id,
        pack: pack_id.zip(rev),
        updated_utc,
    })
}

/// The runs that pass validation.
fn readable_runs(c: &Connection, ids: &[String]) -> Result<Vec<LoadedRun>, StoreError> {
    let mut out = Vec::new();
    for id in ids {
        match load_run(c, id) {
            Ok(l) => out.push(l),
            Err(e) if e.code() == "corrupt" => {}
            Err(e) => return Err(e),
        }
    }
    Ok(out)
}

/// What the view keeps for a thread; null without a saved state.
fn view_of(c: &Connection, thread_id: &str) -> Result<Value, StoreError> {
    Ok(threads::state_get(c, thread_id)?.map_or(Value::Null, |s| s.view))
}

pub(crate) fn run_status(l: &LoadedRun) -> RunStatus {
    RunStatus {
        run_id: l.run.id().as_str().to_owned(),
        thread_id: l.thread_id.clone(),
        kind: l.run.kind(),
        cursor: l.run.cursor(),
        total: l.run.order().len(),
        finished: l.run.is_finished(),
        current: l.run.current(),
        updated_utc: l.updated_utc,
    }
}

pub(crate) fn insert_run(c: &Connection, l: &LoadedRun) -> Result<(), StoreError> {
    c.execute(
        "INSERT INTO assessment_run(id, session_id, thread_id, pack_id, rev, cursor, state_json, updated_utc, finished_utc)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![
            l.run.id().as_str(),
            l.session_id,
            l.thread_id,
            l.pack.as_ref().map(|p| p.0.clone()),
            l.pack.as_ref().map(|p| p.1),
            l.run.cursor() as i64,
            serde_json::to_string(&l.run).map_err(|_| StoreError::WriteFailed)?,
            l.updated_utc,
            l.run.result().ok().map(|r| r.finished_utc.0)
        ],
    )?;
    Ok(())
}

pub(crate) fn update_run(
    c: &Connection,
    run: &AssessmentRun,
    now: UtcMillis,
) -> Result<(), StoreError> {
    c.execute(
        "UPDATE assessment_run SET cursor=?2, state_json=?3, updated_utc=?4, finished_utc=?5 WHERE id=?1",
        params![
            run.id().as_str(),
            run.cursor() as i64,
            serde_json::to_string(run).map_err(|_| StoreError::WriteFailed)?,
            now.0,
            run.result().ok().map(|r| r.finished_utc.0)
        ],
    )?;
    Ok(())
}

/// The plan book rebuilt from its rows and re-validated by the core.
pub(crate) fn load_plan(c: &Connection) -> Result<PlanBook, StoreError> {
    let mut st = c.prepare("SELECT rev, parent_rev, status, data_json FROM plan ORDER BY rev")?;
    let rows = st
        .query_map([], |r| {
            Ok((
                r.get::<_, u32>(0)?,
                r.get::<_, Option<u32>>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut revisions = Vec::new();
    let mut active = None;
    for (rev, parent, status, data) in rows {
        let content: serde_json::Value =
            serde_json::from_str(&data).map_err(|_| corrupt("a plan revision does not parse"))?;
        if status == "active" {
            active = Some(rev);
        }
        revisions.push(serde_json::json!({"rev": rev, "parent": parent, "content": content}));
    }
    serde_json::from_value(serde_json::json!({"revisions": revisions, "active": active}))
        .map_err(|_| corrupt("the plan book failed validation"))
}

/// Writes the whole plan book (rows are immutable revisions plus the active marker).
pub(crate) fn write_plan(c: &Connection, book: &PlanBook) -> Result<(), StoreError> {
    let active = book.active().map(|r| r.rev);
    let stored: BTreeSet<u32> = {
        let mut st = c.prepare("SELECT rev FROM plan")?;
        st.query_map([], |r| r.get::<_, u32>(0))?
            .collect::<rusqlite::Result<_>>()?
    };
    // Clear the active marker first: at most one active row at any time (unique index).
    c.execute(
        "UPDATE plan SET status='archived' WHERE status='active'",
        [],
    )?;
    for r in book.revisions() {
        let status = if Some(r.rev) == active {
            "active"
        } else {
            "archived"
        };
        if stored.contains(&r.rev.0) {
            c.execute(
                "UPDATE plan SET status=?2 WHERE rev=?1",
                params![r.rev.0, status],
            )?;
            continue;
        }
        let budget = plan::budget(&r.content.constraints)?;
        c.execute(
            "INSERT INTO plan(rev, parent_rev, goal, budget_minutes, status, data_json) VALUES(?1,?2,?3,?4,?5,?6)",
            params![
                r.rev.0,
                r.parent.map(|p| p.0),
                r.content.goal,
                budget.total_minutes,
                status,
                serde_json::to_string(&r.content).map_err(|_| StoreError::WriteFailed)?
            ],
        )?;
        for n in &r.content.nodes {
            c.execute(
                "INSERT INTO plan_node(rev, node_id, minutes, body_json) VALUES(?1,?2,?3,?4)",
                params![
                    r.rev.0,
                    n.id.as_str(),
                    n.minutes,
                    serde_json::to_string(n).map_err(|_| StoreError::WriteFailed)?
                ],
            )?;
        }
    }
    Ok(())
}

pub(crate) fn parse_id<T>(
    field: &'static str,
    s: &str,
    f: impl Fn(String) -> Result<T, atlas_core::model::IdError>,
) -> Result<T, StoreError> {
    f(s.to_owned()).map_err(|_| StoreError::Invalid {
        field,
        reason: "must be 1-64 characters of A-Z a-z 0-9 . _ -",
    })
}

impl Store {
    /// Registers a pack (built-in packs at startup, validated generated packs later).
    /// Returns whether it was new.
    pub fn pack_register(&mut self, pack: &Pack, now: UtcMillis) -> Result<bool, StoreError> {
        self.write(now, |w| {
            let new = put_pack(w, pack)?;
            if !new {
                w.unchanged();
            }
            Ok(new)
        })
    }

    /// Starts a session on a task of a stored pack and makes it the thread's current
    /// session. Starting the same session again returns it unchanged.
    #[allow(clippy::too_many_arguments)]
    pub fn session_begin(
        &mut self,
        thread_id: &str,
        session_id: &str,
        pack: (&str, u32),
        task: &str,
        mode: Mode,
        seed: u64,
        now: UtcMillis,
    ) -> Result<SessionOpened, StoreError> {
        self.begin(thread_id, session_id, pack, task, (mode, seed), true, now)
    }

    /// Starts a guided session on a task of a stored pack beside the thread's current session,
    /// which stays the thread's: a practice inside a conversation neither locks the chat nor
    /// lifts the lock of a solo task. Starting the same session again returns it unchanged.
    pub fn session_begin_aside(
        &mut self,
        thread_id: &str,
        session_id: &str,
        pack: (&str, u32),
        task: &str,
        now: UtcMillis,
    ) -> Result<SessionOpened, StoreError> {
        self.begin(
            thread_id,
            session_id,
            pack,
            task,
            (Mode::Guided, 0),
            false,
            now,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn begin(
        &mut self,
        thread_id: &str,
        session_id: &str,
        pack: (&str, u32),
        task: &str,
        (mode, seed): (Mode, u64),
        link: bool,
        now: UtcMillis,
    ) -> Result<SessionOpened, StoreError> {
        model::id("thread_id", thread_id)?;
        let sid = parse_id("session_id", session_id, SessionId::new)?;
        let pid = parse_id("pack", pack.0, PackId::new)?;
        let tid = parse_id("task", task, TaskId::new)?;
        self.write(now, |w| {
            require_thread(w, thread_id)?;
            let exists: i64 = w.query_row(
                "SELECT count(*) FROM session WHERE id=?1",
                [session_id],
                |r| r.get(0),
            )?;
            if exists > 0 {
                let l = load_session(w, session_id)?;
                let same = l.thread_id == thread_id
                    && l.session.pack().id == pid
                    && l.session.pack().rev == Revision(pack.1)
                    && l.session.task_id() == &tid
                    && l.session.mode() == mode
                    && l.session.seed() == seed;
                if !same {
                    return Err(StoreError::Conflict {
                        detail: "another session has this identifier",
                    });
                }
                // Beginning an existing session again selects it for the thread.
                let linked = threads::state_get(w, thread_id)?.and_then(|s| s.session_id);
                if !link || linked.as_deref() == Some(session_id) {
                    w.unchanged();
                } else {
                    threads::link_session(w, thread_id, session_id, now)?;
                    threads::touch_thread(w, thread_id, now)?;
                }
                return Ok(SessionOpened {
                    thread_id: l.thread_id,
                    view: l.session.view(),
                    task: l.session.task_view(),
                });
            }
            let p = load_pack(w, pid.as_str(), pack.1)?;
            let s = Session::begin(sid, &p, &tid, mode, seed)?;
            insert_session(w, thread_id, &s, now.0)?;
            if link {
                threads::link_session(w, thread_id, session_id, now)?;
            }
            threads::touch_thread(w, thread_id, now)?;
            Ok(SessionOpened {
                thread_id: thread_id.to_owned(),
                view: s.view(),
                task: s.task_view(),
            })
        })
    }

    /// The session as the view resumes it, re-validated on load.
    pub fn session_open(&mut self, session_id: &str) -> Result<SessionOpened, StoreError> {
        model::id("session_id", session_id)?;
        self.read(|c| {
            let l = load_session(c, session_id)?;
            Ok(SessionOpened {
                thread_id: l.thread_id,
                view: l.session.view(),
                task: l.session.task_view(),
            })
        })
    }

    /// Saves a sequenced draft of the scene into the session snapshot.
    pub fn draft_save(
        &mut self,
        session_id: &str,
        seq: u64,
        scene: SceneState,
        now: UtcMillis,
    ) -> Result<u64, StoreError> {
        model::id("session_id", session_id)?;
        self.write(now, |w| {
            let mut l = load_session(w, session_id)?;
            l.session.save_draft(seq, scene)?;
            update_session(w, &l.session)?;
            threads::touch_thread(w, &l.thread_id, now)?;
            Ok(seq)
        })
    }

    /// Records the next level of help before it is shown and returns it. The core
    /// decides the level; a repeated delivery of `client_event` returns the same record
    /// and writes nothing new.
    pub fn hint_request(
        &mut self,
        session_id: &str,
        client_event: &str,
        now: UtcMillis,
    ) -> Result<Help, StoreError> {
        model::id("session_id", session_id)?;
        let event = parse_id("client_event", client_event, ClientEventId::new)?;
        // The store has no cross-session protected context yet; the mode is enforced.
        self.help_step(session_id, now, |s| s.hint(event, now, false))
    }

    /// The learner asked for the solution: the session waits for the confirmation.
    /// Nothing is shown and nothing counts as help.
    pub fn solution_offer(&mut self, session_id: &str, now: UtcMillis) -> Result<(), StoreError> {
        model::id("session_id", session_id)?;
        self.help_step(session_id, now, |s| s.offer_solution(false))
    }

    /// The learner declined the offered solution.
    pub fn solution_decline(&mut self, session_id: &str, now: UtcMillis) -> Result<(), StoreError> {
        model::id("session_id", session_id)?;
        // Without a pending offer nothing changes and nothing is written.
        let pending = self.read(|c| Ok(load_session(c, session_id)?.session.solution_offered()))?;
        if !pending {
            return Ok(());
        }
        self.help_step(session_id, now, |s| {
            s.decline_solution();
            Ok(())
        })
    }

    /// The one confirmation of an offered solution: records it before it is shown and
    /// returns it. A repeated delivery returns the same record.
    pub fn solution_confirm(
        &mut self,
        session_id: &str,
        client_event: &str,
        now: UtcMillis,
    ) -> Result<Help, StoreError> {
        model::id("session_id", session_id)?;
        let event = parse_id("client_event", client_event, ClientEventId::new)?;
        self.help_step(session_id, now, |s| s.confirm_solution(event, now, false))
    }

    /// One help action on a stored session, saved in one transaction with its result.
    fn help_step<T>(
        &mut self,
        session_id: &str,
        now: UtcMillis,
        step: impl FnOnce(&mut Session) -> Result<T, atlas_core::session::SessionError>,
    ) -> Result<T, StoreError> {
        self.write(now, |w| {
            let mut l = load_session(w, session_id)?;
            let before = l.session.clone();
            let out = step(&mut l.session)?;
            // A repeated delivery changes nothing, so nothing is written.
            if l.session == before {
                w.unchanged();
                return Ok(out);
            }
            update_session(w, &l.session)?;
            threads::touch_thread(w, &l.thread_id, now)?;
            Ok(out)
        })
    }

    /// Grades and records a submission in one transaction: attempt, submission with the
    /// receipt, session snapshot, review memory, a message in the thread. A repeated
    /// delivery of the same event with the same answer records nothing and returns the
    /// original receipt (`replayed`); the same event with another answer is a conflict.
    pub fn attempt_submit(
        &mut self,
        session_id: &str,
        client_event: &str,
        answer: Answer,
        now: UtcMillis,
    ) -> Result<SubmitOutcome, StoreError> {
        self.attempt_submit_with_evidence(session_id, client_event, answer, None, now)
    }

    /// [`Store::attempt_submit`] with the learner's reasoning and confidence (stage 04,
    /// D-62), stored in the same transaction as separate evidence of the attempt and never
    /// read by grading. The evidence is part of the request's identity: a replay must
    /// carry the same evidence, other evidence under the same event is a conflict.
    pub fn attempt_submit_with_evidence(
        &mut self,
        session_id: &str,
        client_event: &str,
        answer: Answer,
        evidence: Option<AnswerEvidence>,
        now: UtcMillis,
    ) -> Result<SubmitOutcome, StoreError> {
        let sid = parse_id("session_id", session_id, SessionId::new)?;
        let event = parse_id("client_event", client_event, ClientEventId::new)?;
        let evidence = crate::study::checked_evidence(evidence)?;
        self.write(now, |w| {
            let mut l = load_session(w, session_id)?;
            let attempt_id = attempt_id_for(&sid, &event);
            let sub = l
                .session
                .submit(event.clone(), answer, attempt_id.clone(), now)?;
            let next = if sub.receipt.solved == Some(true) {
                l.pack
                    .listed()
                    .map(|t| &t.id)
                    .skip_while(|t| *t != l.session.task_id())
                    .nth(1)
                    .cloned()
            } else {
                None
            };
            if sub.replayed {
                let stored = crate::study::stored_evidence_digest(w, attempt_id.as_str())?;
                if stored != evidence_digest(evidence.as_ref()) {
                    return Err(StoreError::Conflict {
                        detail: "this event was recorded with other reasoning or confidence",
                    });
                }
                w.unchanged();
                return Ok(SubmitOutcome {
                    receipt: sub.receipt,
                    replayed: true,
                    next,
                });
            }
            let index = l.session.attempts().len() - 1;
            let receipt = record_attempt(w, &l.session, index, true, |p| w.hit(p))?;
            if let Some(e) = &evidence {
                crate::study::insert_attempt_evidence(
                    w,
                    attempt_id.as_str(),
                    l.session.pack().id.as_str(),
                    e,
                    now,
                )?;
            }
            update_session(w, &l.session)?;
            let attempt = &l.session.attempts()[index];
            threads::append_message(
                w,
                &NewMessage {
                    id: format!("m-{}", attempt.id.as_str()),
                    thread_id: l.thread_id.clone(),
                    kind: MessageKind::System,
                    body: String::new(),
                    attachment: Some(
                        serde_json::to_value(&receipt).map_err(|_| StoreError::WriteFailed)?,
                    ),
                    status: MessageStatus::Complete,
                },
                Some(attempt.id.as_str().to_owned()),
                now,
            )?;
            Ok(SubmitOutcome {
                receipt,
                replayed: false,
                next,
            })
        })
    }

    /// Starts an assessment run over the tasks of a stored pack. Delayed transfer leaves
    /// out items that can be answered by picking.
    #[allow(clippy::too_many_arguments)]
    pub fn run_start(
        &mut self,
        run_id: &str,
        thread_id: Option<&str>,
        kind: AssessmentKind,
        pack: (&str, u32),
        seed: u64,
        now: UtcMillis,
    ) -> Result<RunStatus, StoreError> {
        let rid = parse_id("run_id", run_id, RunId::new)?;
        model::id("pack", pack.0)?;
        if let Some(t) = thread_id {
            model::id("thread_id", t)?;
        }
        self.write(now, |w| {
            if let Some(t) = thread_id {
                require_thread(w, t)?;
            }
            let exists: i64 = w.query_row(
                "SELECT count(*) FROM assessment_run WHERE id=?1",
                [run_id],
                |r| r.get(0),
            )?;
            let p = load_pack(w, pack.0, pack.1)?;
            let mut items = items_from_pack(&p);
            if kind == AssessmentKind::DelayedTransfer {
                items.retain(|i| !i.expected.is_guessable());
            }
            let run = AssessmentRun::start(rid, kind, items, seed, now)?;
            if exists > 0 {
                // The same request again (a retried delivery) returns the stored run as it
                // is now; another request under this identifier is a conflict.
                let l = load_run(w, run_id)?;
                let same = l.thread_id.as_deref() == thread_id
                    && l.pack == Some((pack.0.to_owned(), pack.1))
                    && l.run.kind() == kind
                    && l.run.order() == run.order();
                if !same {
                    return Err(StoreError::Conflict {
                        detail: "another assessment run has this identifier",
                    });
                }
                w.unchanged();
                return Ok(run_status(&l));
            }
            let l = LoadedRun {
                run,
                thread_id: thread_id.map(str::to_owned),
                session_id: None,
                pack: Some((pack.0.to_owned(), pack.1)),
                updated_utc: now.0,
            };
            insert_run(w, &l)?;
            if let Some(t) = thread_id {
                threads::touch_thread(w, t, now)?;
            }
            Ok(run_status(&l))
        })
    }

    /// The run as the view resumes it: same item order, cursor and partial input.
    pub fn run_status(&mut self, run_id: &str) -> Result<RunStatus, StoreError> {
        model::id("run_id", run_id)?;
        self.read(|c| Ok(run_status(&load_run(c, run_id)?)))
    }

    /// Unfinished runs (interrupted exams and checks), most recent first.
    /// A run that fails validation is left out, not fatal: [`Store::thread_open`] names it.
    pub fn runs_open(&mut self) -> Result<Vec<RunStatus>, StoreError> {
        self.read(|c| {
            let ids: Vec<String> = {
                let mut st = c.prepare(
                    "SELECT id FROM assessment_run WHERE finished_utc IS NULL ORDER BY updated_utc DESC, id",
                )?;
                st.query_map([], |r| r.get(0))?
                    .collect::<rusqlite::Result<_>>()?
            };
            Ok(readable_runs(c, &ids)?.iter().map(run_status).collect())
        })
    }

    /// Whether an unfinished check asks about this thread: its own, or one started elsewhere
    /// (a mixed check) that has items of the thread's pack. A check the learner discarded
    /// (`view.discarded` of the thread it was started in) no longer counts.
    pub fn check_open_for(&mut self, thread_id: &str) -> Result<bool, StoreError> {
        model::id("thread_id", thread_id)?;
        self.read(|c| {
            let topic = require_thread(c, thread_id)?.topic;
            let view = view_of(c, thread_id)?;
            let mut packs: Vec<String> = {
                let mut st =
                    c.prepare("SELECT DISTINCT pack_id FROM session WHERE thread_id=?1")?;
                st.query_map([thread_id], |r| r.get(0))?
                    .collect::<rusqlite::Result<_>>()?
            };
            packs.extend(topic.map(|t| format!("atlas.{t}")));
            packs.extend(view["pack"]["id"].as_str().map(str::to_owned));
            let ids: Vec<String> = {
                let mut st =
                    c.prepare("SELECT id FROM assessment_run WHERE finished_utc IS NULL")?;
                st.query_map([], |r| r.get(0))?
                    .collect::<rusqlite::Result<_>>()?
            };
            for l in readable_runs(c, &ids)? {
                let own = l.thread_id.as_deref() == Some(thread_id);
                let about = own
                    || l.pack.as_ref().is_some_and(|(p, _)| packs.contains(p))
                    || l.run
                        .sources()
                        .iter()
                        .flatten()
                        .any(|s| packs.iter().any(|p| p == s.pack.as_str()));
                if !about {
                    continue;
                }
                let home = match &l.thread_id {
                    Some(t) => view_of(c, t)?,
                    None => Value::Null,
                };
                let discarded = home["discarded"]
                    .as_array()
                    .is_some_and(|d| d.iter().any(|x| x == l.run.id().as_str()));
                if !discarded {
                    return Ok(true);
                }
            }
            Ok(false)
        })
    }

    /// Saves the partial input of the current item.
    pub fn run_pending_save(
        &mut self,
        run_id: &str,
        text: &str,
        now: UtcMillis,
    ) -> Result<RunStatus, StoreError> {
        model::id("run_id", run_id)?;
        self.write(now, |w| {
            let mut l = load_run(w, run_id)?;
            l.run.save_pending(text)?;
            update_run(w, &l.run, now)?;
            l.updated_utc = now.0;
            Ok(run_status(&l))
        })
    }

    /// Answers the current item; the cursor moves on and is stored at once.
    pub fn run_answer(
        &mut self,
        run_id: &str,
        answer: Answer,
        now: UtcMillis,
    ) -> Result<RunStatus, StoreError> {
        self.run_answer_with_evidence(run_id, answer, None, now)
    }

    /// [`Store::run_answer`] with the learner's reasoning and confidence for the item
    /// answered (stage 04, D-62), stored as separate evidence in the same transaction.
    /// The run still reveals nothing before it is finished.
    pub fn run_answer_with_evidence(
        &mut self,
        run_id: &str,
        answer: Answer,
        evidence: Option<AnswerEvidence>,
        now: UtcMillis,
    ) -> Result<RunStatus, StoreError> {
        model::id("run_id", run_id)?;
        let evidence = crate::study::checked_evidence(evidence)?;
        self.write(now, |w| {
            let mut l = load_run(w, run_id)?;
            let index = l.run.cursor();
            l.run.submit(answer)?;
            update_run(w, &l.run, now)?;
            if let Some(e) = &evidence {
                let topic = crate::study::item_topic(&l, index);
                crate::study::insert_run_evidence(w, run_id, index, &topic, e, now)?;
            }
            l.updated_utc = now.0;
            Ok(run_status(&l))
        })
    }

    /// Finishes a run (every item answered) and returns the score with explanations.
    /// Finishing again returns the first result.
    pub fn run_finish(
        &mut self,
        run_id: &str,
        now: UtcMillis,
    ) -> Result<AssessmentResult, StoreError> {
        model::id("run_id", run_id)?;
        self.write(now, |w| {
            let mut l = load_run(w, run_id)?;
            if l.run.is_finished() {
                w.unchanged();
                return Ok(l.run.result()?);
            }
            let result = l.run.finish(now)?;
            update_run(w, &l.run, now)?;
            Ok(result)
        })
    }

    /// The plan book: every revision and the active one.
    pub fn plan_book(&mut self) -> Result<PlanBook, StoreError> {
        self.read(load_plan)
    }

    /// A proposal for a new plan against the active revision (nothing is stored).
    pub fn plan_propose(
        &mut self,
        goal: &str,
        constraints: StudyConstraints,
        nodes: Vec<PlanNode>,
    ) -> Result<Proposal, StoreError> {
        model::label("goal", goal, model::MAX_TITLE_CHARS)?;
        model::plan_nodes(&nodes)?;
        let book = self.plan_book()?;
        Ok(book.propose(goal, constraints, nodes)?)
    }

    /// A placement proposal: passed nodes move to the end (nothing is stored).
    pub fn plan_propose_placement(&mut self, passed: &[NodeId]) -> Result<Proposal, StoreError> {
        let book = self.plan_book()?;
        Ok(book.propose_placement(passed)?)
    }

    /// Applies a proposal if its base is still the active revision.
    pub fn plan_apply(
        &mut self,
        proposal: Proposal,
        completed: &BTreeSet<NodeId>,
        now: UtcMillis,
    ) -> Result<PlanRev, StoreError> {
        self.write(now, |w| {
            let mut book = load_plan(w)?;
            let rev = book.apply(proposal, completed)?;
            write_plan(w, &book)?;
            Ok(rev)
        })
    }

    /// Returns to the parent of the active revision.
    pub fn plan_undo(&mut self, now: UtcMillis) -> Result<PlanRev, StoreError> {
        self.write(now, |w| {
            let mut book = load_plan(w)?;
            let rev = book.undo()?;
            write_plan(w, &book)?;
            Ok(rev)
        })
    }

    /// Everything a view needs to reopen a thread. A session that fails validation does not
    /// hide the thread: `session_error` names the problem and the rest still opens.
    pub fn thread_open(&mut self, thread_id: &str) -> Result<ThreadDetail, StoreError> {
        model::id("thread_id", thread_id)?;
        self.read(|c| {
            let thread = require_thread(c, thread_id)?;
            let state = threads::state_get(c, thread_id)?;
            let messages = threads::messages_of(c, thread_id)?;
            let (session, session_error) = match state.as_ref().and_then(|s| s.session_id.clone()) {
                None => (None, None),
                Some(sid) => match load_session(c, &sid) {
                    Ok(l) => (
                        Some(SessionOpened {
                            thread_id: l.thread_id,
                            view: l.session.view(),
                            task: l.session.task_view(),
                        }),
                        None,
                    ),
                    Err(e) => (None, Some(e.code())),
                },
            };
            let ids: Vec<String> = {
                let mut st = c.prepare(
                    "SELECT id FROM assessment_run WHERE thread_id=?1 ORDER BY updated_utc DESC, id",
                )?;
                st.query_map([thread_id], |r| r.get(0))?
                    .collect::<rusqlite::Result<_>>()?
            };
            // A run that fails validation is reported, not fatal: the thread still opens.
            let mut runs = Vec::new();
            let mut run_errors = Vec::new();
            for id in ids {
                match load_run(c, &id) {
                    Ok(l) => runs.push(run_status(&l)),
                    Err(e) if e.code() == "corrupt" => run_errors.push(id),
                    Err(e) => return Err(e),
                }
            }
            Ok(ThreadDetail {
                thread,
                state,
                messages,
                session,
                session_error,
                runs,
                run_errors,
            })
        })
    }
}

/// A thread with everything it owns, for reopening.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ThreadDetail {
    /// The thread.
    pub thread: ThreadSummary,
    /// Saved working state.
    pub state: Option<crate::model::ThreadState>,
    /// Messages in order.
    pub messages: Vec<crate::model::Message>,
    /// The current session, re-validated.
    pub session: Option<SessionOpened>,
    /// Error code when the current session failed validation on load.
    pub session_error: Option<&'static str>,
    /// Assessment runs of this thread.
    pub runs: Vec<RunStatus>,
    /// Runs of the thread that failed validation on load (identifiers); not in `runs`.
    pub run_errors: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attempt_ids_are_derived_from_session_and_event() {
        let s = SessionId::new("s-1").unwrap();
        let e = ClientEventId::new("e-1").unwrap();
        let a = attempt_id_for(&s, &e);
        assert_eq!(a, attempt_id_for(&s, &e), "same delivery, same attempt");
        assert_ne!(a, attempt_id_for(&s, &ClientEventId::new("e-2").unwrap()));
        assert_ne!(a, attempt_id_for(&SessionId::new("s-2").unwrap(), &e));
        assert_eq!(a.as_str().len(), 42);
        let long = "x".repeat(64);
        let b = attempt_id_for(
            &SessionId::new(long.clone()).unwrap(),
            &ClientEventId::new(long).unwrap(),
        );
        assert!(b.as_str().len() <= 64);
    }

    #[test]
    fn modes_are_stored_with_the_reference_names() {
        for m in [Mode::Guided, Mode::Solo, Mode::Review, Mode::Exam] {
            assert_eq!(serde_json::to_value(m).unwrap(), mode_str(m));
        }
    }
}
