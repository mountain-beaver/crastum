//! Threads, their working state, messages, library notes and preferences.

use atlas_core::model::UtcMillis;
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde_json::{Value, json};

use crate::model::{self, *};
use crate::{FailPoint, Store, StoreError, device};

pub(crate) fn summary_from_row(r: &Row<'_>) -> rusqlite::Result<(ThreadSummaryRaw, String)> {
    Ok((
        ThreadSummaryRaw {
            id: r.get(0)?,
            subject: r.get(1)?,
            title: r.get(2)?,
            topic: r.get(4)?,
            created_utc: r.get(5)?,
            updated_utc: r.get(6)?,
            archived: r.get::<_, i64>(7)? != 0,
            pinned: r.get::<_, i64>(8)? != 0,
            chat_mode: r.get(9)?,
        },
        r.get(3)?,
    ))
}

/// A thread row before its kind is checked.
pub(crate) struct ThreadSummaryRaw {
    id: String,
    subject: String,
    title: String,
    topic: Option<String>,
    created_utc: i64,
    updated_utc: i64,
    archived: bool,
    pinned: bool,
    chat_mode: String,
}

const THREAD_COLUMNS: &str =
    "id, subject, title, kind, topic, created_utc, updated_utc, archived, pinned, chat_mode";

fn finish(raw: (ThreadSummaryRaw, String)) -> Result<ThreadSummary, StoreError> {
    let (r, kind) = raw;
    Ok(ThreadSummary {
        id: r.id,
        subject: r.subject,
        title: r.title,
        kind: ThreadKind::parse(&kind)?,
        topic: r.topic,
        created_utc: r.created_utc,
        updated_utc: r.updated_utc,
        archived: r.archived,
        pinned: r.pinned,
        chat_mode: ThreadMode::parse(&r.chat_mode)?,
    })
}

pub(crate) fn thread_get(c: &Connection, id: &str) -> Result<Option<ThreadSummary>, StoreError> {
    c.query_row(
        &format!("SELECT {THREAD_COLUMNS} FROM thread WHERE id=?1"),
        [id],
        summary_from_row,
    )
    .optional()?
    .map(finish)
    .transpose()
}

pub(crate) fn threads_all(
    c: &Connection,
    archived: bool,
) -> Result<Vec<ThreadSummary>, StoreError> {
    let sql = if archived {
        format!("SELECT {THREAD_COLUMNS} FROM thread ORDER BY pinned DESC, updated_utc DESC, id")
    } else {
        format!(
            "SELECT {THREAD_COLUMNS} FROM thread WHERE archived=0 ORDER BY pinned DESC, updated_utc DESC, id"
        )
    };
    let mut st = c.prepare(&sql)?;
    let rows = st.query_map([], summary_from_row)?;
    rows.map(|r| finish(r?)).collect()
}

pub(crate) fn insert_thread(c: &Connection, t: &ThreadSummary) -> Result<(), StoreError> {
    c.execute(
        "INSERT INTO thread(id, subject, title, updated_utc, archived, kind, topic, created_utc, pinned, chat_mode)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        params![
            t.id,
            t.subject,
            t.title,
            t.updated_utc,
            i64::from(t.archived),
            t.kind.as_str(),
            t.topic,
            t.created_utc,
            i64::from(t.pinned),
            t.chat_mode.as_str()
        ],
    )?;
    Ok(())
}

pub(crate) fn touch_thread(c: &Connection, id: &str, now: UtcMillis) -> Result<(), StoreError> {
    c.execute(
        "UPDATE thread SET updated_utc=max(updated_utc, ?2) WHERE id=?1",
        params![id, now.0],
    )?;
    Ok(())
}

pub(crate) fn require_thread(c: &Connection, id: &str) -> Result<ThreadSummary, StoreError> {
    thread_get(c, id)?.ok_or(StoreError::NotFound { what: "thread" })
}

pub(crate) fn state_get(c: &Connection, thread: &str) -> Result<Option<ThreadState>, StoreError> {
    let row = c
        .query_row(
            "SELECT thread_id, session_id, note, draft, scene_json, view_json, seq, updated_utc
             FROM thread_state WHERE thread_id=?1",
            [thread],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, i64>(6)?,
                    r.get::<_, i64>(7)?,
                ))
            },
        )
        .optional()?;
    row.map(
        |(thread_id, session_id, note, draft, scene, view, seq, updated_utc)| {
            Ok(ThreadState {
                thread_id,
                session_id,
                note,
                draft,
                scene: json(&scene)?,
                view: json(&view)?,
                seq: u64::try_from(seq).map_err(|_| StoreError::Corrupt {
                    detail: "a negative sequence",
                })?,
                updated_utc,
            })
        },
    )
    .transpose()
}

pub(crate) fn json(s: &str) -> Result<Value, StoreError> {
    serde_json::from_str(s).map_err(|_| StoreError::Corrupt {
        detail: "a stored JSON value does not parse",
    })
}

pub(crate) fn insert_state(c: &Connection, s: &ThreadState) -> Result<(), StoreError> {
    c.execute(
        "INSERT INTO thread_state(thread_id, session_id, note, draft, scene_json, view_json, seq, updated_utc)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
        params![
            s.thread_id,
            s.session_id,
            s.note,
            s.draft,
            model::state("scene", &s.scene)?,
            model::state("view", &s.view)?,
            i64::try_from(s.seq).map_err(|_| StoreError::Invalid {
                field: "seq",
                reason: "is too large",
            })?,
            s.updated_utc
        ],
    )?;
    Ok(())
}

/// Deletes a thread with everything that belongs to it (see [`Store::thread_delete`]).
pub(crate) fn delete_rows(w: &Connection, id: &str) -> Result<(), StoreError> {
    const SESSIONS: &str = "(SELECT id FROM session WHERE thread_id=?1)";
    let attempts: Vec<String> = {
        let mut st = w.prepare(&format!(
            "SELECT attempt_id FROM submission WHERE session_id IN {SESSIONS}"
        ))?;
        st.query_map([id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?
    };
    for sql in [
        format!(
            "DELETE FROM answer_evidence WHERE run_id IN
               (SELECT id FROM assessment_run WHERE thread_id=?1 OR session_id IN {SESSIONS})"
        ),
        format!("DELETE FROM assessment_run WHERE thread_id=?1 OR session_id IN {SESSIONS}"),
        "DELETE FROM message WHERE thread_id=?1".to_owned(),
        "DELETE FROM thread_state WHERE thread_id=?1".to_owned(),
        format!("DELETE FROM submission WHERE session_id IN {SESSIONS}"),
        "DELETE FROM session WHERE thread_id=?1".to_owned(),
        "UPDATE note SET thread_id=NULL WHERE thread_id=?1".to_owned(),
    ] {
        w.execute(&sql, [id])?;
    }
    for a in &attempts {
        w.execute("DELETE FROM answer_evidence WHERE attempt_id=?1", [a])?;
        w.execute("DELETE FROM diagnostic_evidence WHERE attempt_id=?1", [a])?;
        w.execute(
            "UPDATE message SET attempt_id=NULL WHERE attempt_id=?1",
            [a],
        )?;
        w.execute(
            "DELETE FROM attempt WHERE id=?1
               AND NOT EXISTS(SELECT 1 FROM review WHERE last_attempt=?1)",
            [a],
        )?;
    }
    delete_practice(w, id)?;
    w.execute("DELETE FROM thread WHERE id=?1", [id])?;
    Ok(())
}

/// Deletes the questions of "Check understanding" of a topic that nothing needs any more: no
/// review card (it keeps its attempt), no session elsewhere. A pack the sync knows stays: its
/// topic can come back whole from another device (docs/sync.md).
fn delete_practice(w: &Connection, thread: &str) -> Result<(), StoreError> {
    let unused: Vec<(String, u32)> = {
        let mut st = w.prepare(
            "SELECT p.pack_id, p.rev FROM practice_pack p WHERE p.thread_id=?1
               AND NOT EXISTS(SELECT 1 FROM attempt x WHERE x.pack_id=p.pack_id AND x.rev=p.rev)
               AND NOT EXISTS(SELECT 1 FROM session x WHERE x.pack_id=p.pack_id AND x.rev=p.rev)
               AND NOT EXISTS(SELECT 1 FROM assessment_run x WHERE x.pack_id=p.pack_id AND x.rev=p.rev)
               AND NOT EXISTS(SELECT 1 FROM review_answer x WHERE x.pack_id=p.pack_id AND x.rev=p.rev)
               AND NOT EXISTS(SELECT 1 FROM resume x WHERE x.pack_id=p.pack_id AND x.rev=p.rev)
               AND NOT EXISTS(SELECT 1 FROM sync_field x WHERE x.kind='pack' AND x.id=p.pack_id||'@'||p.rev)",
        )?;
        st.query_map([thread], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?
    };
    for (pack, rev) in &unused {
        // The link goes with its record.
        w.execute(
            "DELETE FROM generated_pack WHERE pack_id=?1 AND rev=?2",
            params![pack, rev],
        )?;
        w.execute(
            "DELETE FROM pack WHERE id=?1 AND rev=?2",
            params![pack, rev],
        )?;
    }
    // What stays belongs to no topic of this device now.
    w.execute("DELETE FROM practice_pack WHERE thread_id=?1", [thread])?;
    Ok(())
}

/// Links a thread to its current session, creating an empty working state if needed.
pub(crate) fn link_session(
    c: &Connection,
    thread: &str,
    session: &str,
    now: UtcMillis,
) -> Result<(), StoreError> {
    c.execute(
        "INSERT INTO thread_state(thread_id, session_id, note, draft, scene_json, view_json, seq, updated_utc)
         VALUES(?1,?2,'','','{}','{}',0,?3)
         ON CONFLICT(thread_id) DO UPDATE SET session_id=excluded.session_id, updated_utc=excluded.updated_utc",
        params![thread, session, now.0],
    )?;
    Ok(())
}

pub(crate) fn messages_of(c: &Connection, thread: &str) -> Result<Vec<Message>, StoreError> {
    messages_where(c, "thread_id=?1 ORDER BY ordinal", thread)
}

/// The message with this identifier (primary key lookup), if any.
pub(crate) fn message_get(c: &Connection, id: &str) -> Result<Option<Message>, StoreError> {
    Ok(messages_where(c, "id=?1", id)?.pop())
}

fn messages_where(c: &Connection, filter: &str, arg: &str) -> Result<Vec<Message>, StoreError> {
    let mut st = c.prepare(&format!(
        "SELECT id, thread_id, ordinal, kind, body, attachment_json, status, attempt_id, created_utc
         FROM message WHERE {filter}"
    ))?;
    let rows = st.query_map([arg], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, i64>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, Option<String>>(5)?,
            r.get::<_, String>(6)?,
            r.get::<_, Option<String>>(7)?,
            r.get::<_, i64>(8)?,
        ))
    })?;
    rows.map(|row| {
        let (id, thread_id, ordinal, kind, body, attachment, status, attempt_id, created_utc) =
            row?;
        Ok(Message {
            id,
            thread_id,
            ordinal: u32::try_from(ordinal).map_err(|_| StoreError::Corrupt {
                detail: "a message ordinal is out of range",
            })?,
            kind: MessageKind::parse(&kind)?,
            body,
            attachment: attachment.as_deref().map(json).transpose()?,
            status: MessageStatus::parse(&status)?,
            attempt_id,
            created_utc,
        })
    })
    .collect()
}

pub(crate) fn insert_message(c: &Connection, m: &Message) -> Result<(), StoreError> {
    let attachment = m.attachment.as_ref().map(model::attachment).transpose()?;
    c.execute(
        "INSERT INTO message(id, thread_id, ordinal, kind, body, attachment_json, attempt_id, status, created_utc)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![
            m.id,
            m.thread_id,
            m.ordinal,
            m.kind.as_str(),
            m.body,
            attachment,
            m.attempt_id,
            m.status.as_str(),
            m.created_utc
        ],
    )?;
    Ok(())
}

/// Appends a message at the next ordinal. Returns the stored message.
pub(crate) fn append_message(
    c: &Connection,
    m: &NewMessage,
    attempt_id: Option<String>,
    now: UtcMillis,
) -> Result<Message, StoreError> {
    let next: i64 = c.query_row(
        "SELECT coalesce(max(ordinal),0)+1 FROM message WHERE thread_id=?1",
        [&m.thread_id],
        |r| r.get(0),
    )?;
    let ordinal = u32::try_from(next).unwrap_or(u32::MAX);
    if ordinal > MAX_MESSAGES_PER_THREAD {
        return Err(StoreError::Invalid {
            field: "message",
            reason: "the thread holds the maximum number of messages",
        });
    }
    let msg = Message {
        id: m.id.clone(),
        thread_id: m.thread_id.clone(),
        ordinal,
        kind: m.kind,
        body: m.body.clone(),
        attachment: m.attachment.clone(),
        status: m.status,
        attempt_id,
        created_utc: now.0,
    };
    insert_message(c, &msg)?;
    touch_thread(c, &m.thread_id, now)?;
    Ok(msg)
}

pub(crate) fn notes_all(c: &Connection) -> Result<Vec<Note>, StoreError> {
    let mut st = c.prepare(
        "SELECT id, topic, thread_id, body, updated_utc FROM note ORDER BY updated_utc DESC, id",
    )?;
    let rows = st.query_map([], |r| {
        Ok(Note {
            id: r.get(0)?,
            topic: r.get(1)?,
            thread_id: r.get(2)?,
            body: r.get(3)?,
            updated_utc: r.get(4)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

pub(crate) fn insert_note(c: &Connection, n: &Note) -> Result<(), StoreError> {
    c.execute(
        "INSERT INTO note(id, topic, thread_id, body, updated_utc) VALUES(?1,?2,?3,?4,?5)",
        params![n.id, n.topic, n.thread_id, n.body, n.updated_utc],
    )?;
    Ok(())
}

/// Preferences that are set (absent fields are at their default).
pub(crate) fn preferences_set(c: &Connection) -> Result<PreferencePatch, StoreError> {
    let mut patch = PreferencePatch::default();
    let mut st = c.prepare("SELECT name, value_json FROM setting ORDER BY name")?;
    let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    let bad = || StoreError::Corrupt {
        detail: "a stored preference is invalid",
    };
    for row in rows {
        let (name, value) = row?;
        match name.as_str() {
            "theme" => patch.theme = Some(serde_json::from_str(&value).map_err(|_| bad())?),
            "grid" => patch.grid = Some(serde_json::from_str(&value).map_err(|_| bad())?),
            "mode" => patch.mode = Some(serde_json::from_str(&value).map_err(|_| bad())?),
            "plan_view" => patch.plan_view = Some(serde_json::from_str(&value).map_err(|_| bad())?),
            "locale" => patch.locale = Some(serde_json::from_str(&value).map_err(|_| bad())?),
            // Read below: it counts only without a `locale`.
            device::LANGUAGE => {}
            // Unknown names come from a newer build sharing the file: ignore, never delete.
            _ => {}
        }
    }
    let mut st = c.prepare("SELECT skill FROM skill_preference WHERE enabled=0 ORDER BY skill")?;
    let off = st
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let any_skill: i64 = c.query_row("SELECT count(*) FROM skill_preference", [], |r| r.get(0))?;
    if any_skill > 0 {
        patch.skills_off = Some(off);
    }
    if patch.locale.is_none() {
        patch.locale = device::language(c)?;
    }
    Ok(patch)
}

/// The preferences that may leave this computer, in the form every build reads.
pub(crate) fn preferences_shared(c: &Connection) -> Result<PreferencePatch, StoreError> {
    let mut patch = preferences_set(c)?;
    patch.locale = patch.locale.filter(|l| !l.only_here());
    Ok(patch)
}

pub(crate) fn effective(p: &PreferencePatch) -> Preferences {
    let d = Preferences::default();
    Preferences {
        theme: p.theme.unwrap_or(d.theme),
        grid: p.grid.unwrap_or(d.grid),
        mode: p.mode.unwrap_or(d.mode),
        skills_off: p.skills_off.clone().unwrap_or(d.skills_off),
        plan_view: p.plan_view.unwrap_or(d.plan_view),
        locale: p.locale.unwrap_or(d.locale),
    }
}

pub(crate) fn write_preferences(c: &Connection, p: &PreferencePatch) -> Result<(), StoreError> {
    p.validate()?;
    let set = |name: &str, v: String| -> Result<(), StoreError> {
        c.execute(
            "INSERT INTO setting(name, value_json) VALUES(?1,?2)
             ON CONFLICT(name) DO UPDATE SET value_json=excluded.value_json",
            params![name, v],
        )?;
        Ok(())
    };
    if let Some(t) = p.theme {
        set("theme", enc(&t))?;
    }
    if let Some(g) = p.grid {
        set("grid", enc(&g))?;
    }
    if let Some(m) = p.mode {
        set("mode", enc(&m))?;
    }
    if let Some(v) = p.plan_view {
        set("plan_view", enc(&v))?;
    }
    if let Some(l) = p.locale {
        device::choose_language(c, l)?;
    }
    if let Some(off) = &p.skills_off {
        c.execute("DELETE FROM skill_preference", [])?;
        for s in off {
            c.execute(
                "INSERT OR IGNORE INTO skill_preference(skill, enabled) VALUES(?1, 0)",
                [s],
            )?;
        }
        // A marker row records that the list was set, even when it is empty.
        c.execute(
            "INSERT OR IGNORE INTO skill_preference(skill, enabled) VALUES('audit', 1)",
            [],
        )?;
    }
    Ok(())
}

/// Serializes a small preference value (cannot fail for these types).
fn enc<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string(v).unwrap_or_default()
}

impl Store {
    /// Creates a thread. Creating the same thread again is a no-op; another thread with
    /// the same identifier is a conflict.
    pub fn thread_create(
        &mut self,
        t: &NewThread,
        now: UtcMillis,
    ) -> Result<ThreadSummary, StoreError> {
        t.validate()?;
        self.write(now, |w| {
            if let Some(existing) = thread_get(w, &t.id)? {
                if existing.subject == t.subject
                    && existing.title == t.title
                    && existing.kind == t.kind
                    && existing.topic == t.topic
                {
                    w.unchanged();
                    return Ok(existing);
                }
                return Err(StoreError::Conflict {
                    detail: "another thread has this identifier",
                });
            }
            let s = ThreadSummary {
                id: t.id.clone(),
                subject: t.subject.clone(),
                title: t.title.clone(),
                kind: t.kind,
                topic: t.topic.clone(),
                created_utc: now.0,
                updated_utc: now.0,
                archived: false,
                pinned: false,
                chat_mode: ThreadMode::default(),
            };
            insert_thread(w, &s)?;
            Ok(s)
        })
    }

    /// Threads: pinned ones first, then most recent first. Archived ones only when asked.
    pub fn thread_list(
        &mut self,
        include_archived: bool,
    ) -> Result<Vec<ThreadSummary>, StoreError> {
        self.read(|c| threads_all(c, include_archived))
    }

    /// Renames a thread.
    pub fn thread_rename(
        &mut self,
        id: &str,
        title: &str,
        now: UtcMillis,
    ) -> Result<ThreadSummary, StoreError> {
        model::id("thread_id", id)?;
        model::label("title", title, MAX_TITLE_CHARS)?;
        self.write(now, |w| {
            require_thread(w, id)?;
            w.execute(
                "UPDATE thread SET title=?2, updated_utc=max(updated_utc, ?3) WHERE id=?1",
                params![id, title, now.0],
            )?;
            require_thread(w, id)
        })
    }

    /// Archives or restores a thread.
    pub fn thread_archive(
        &mut self,
        id: &str,
        archived: bool,
        now: UtcMillis,
    ) -> Result<ThreadSummary, StoreError> {
        model::id("thread_id", id)?;
        self.write(now, |w| {
            require_thread(w, id)?;
            w.execute(
                "UPDATE thread SET archived=?2 WHERE id=?1",
                params![id, i64::from(archived)],
            )?;
            require_thread(w, id)
        })
    }

    /// Pins a thread to the top of the list, or unpins it.
    pub fn thread_pin(
        &mut self,
        id: &str,
        pinned: bool,
        now: UtcMillis,
    ) -> Result<ThreadSummary, StoreError> {
        self.thread_set(id, now, |t| t.pinned = pinned)
    }

    /// Sets the mode of a thread's free chat.
    pub fn thread_set_mode(
        &mut self,
        id: &str,
        mode: ThreadMode,
        now: UtcMillis,
    ) -> Result<ThreadSummary, StoreError> {
        self.thread_set(id, now, |t| t.chat_mode = mode)
    }

    /// Changes how a thread is listed or answered. This is not activity in the thread, so
    /// its time stays; the same value again writes nothing.
    fn thread_set(
        &mut self,
        id: &str,
        now: UtcMillis,
        change: impl Fn(&mut ThreadSummary),
    ) -> Result<ThreadSummary, StoreError> {
        model::id("thread_id", id)?;
        self.write(now, |w| {
            let before = require_thread(w, id)?;
            let mut t = before.clone();
            change(&mut t);
            if t == before {
                w.unchanged();
                return Ok(t);
            }
            w.execute(
                "UPDATE thread SET pinned=?2, chat_mode=?3 WHERE id=?1",
                params![id, i64::from(t.pinned), t.chat_mode.as_str()],
            )?;
            Ok(t)
        })
    }

    /// Deletes a thread with everything that belongs to it: messages, working state,
    /// sessions with their attempts and evidence, and assessment runs. What the learner
    /// keeps apart from the thread stays: library notes (no longer linked to it) and the
    /// review cards, each with the one attempt it refers to. The questions of "Check
    /// understanding" go unless a card or the sync still needs them.
    pub fn thread_delete(&mut self, id: &str, now: UtcMillis) -> Result<(), StoreError> {
        model::id("thread_id", id)?;
        self.write(now, |w| {
            require_thread(w, id)?;
            crate::sync::events::trash(w, id)?;
            delete_rows(w, id)
        })
    }

    /// Saves a thread's working state (note, draft, scene, view). The sequence must be
    /// strictly greater than the stored one; an older save is refused as `Stale`, so a late
    /// write can never overwrite newer work.
    pub fn thread_state_save(
        &mut self,
        s: &ThreadStateSave,
        now: UtcMillis,
    ) -> Result<ThreadState, StoreError> {
        let (scene, view) = s.validate()?;
        let seq = i64::try_from(s.seq).map_err(|_| StoreError::Invalid {
            field: "seq",
            reason: "is too large",
        })?;
        self.write(now, |w| {
            require_thread(w, &s.thread_id)?;
            if let Some(old) = state_get(w, &s.thread_id)?
                && s.seq <= old.seq
            {
                return Err(StoreError::Stale { current: old.seq });
            }
            w.execute(
                "INSERT INTO thread_state(thread_id, session_id, note, draft, scene_json, view_json, seq, updated_utc)
                 VALUES(?1, NULL, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(thread_id) DO UPDATE SET note=excluded.note, draft=excluded.draft,
                   scene_json=excluded.scene_json, view_json=excluded.view_json,
                   seq=excluded.seq, updated_utc=excluded.updated_utc",
                params![s.thread_id, s.note, s.draft, scene, view, seq, now.0],
            )?;
            w.hit(FailPoint::ThreadStateWritten)?;
            touch_thread(w, &s.thread_id, now)?;
            state_get(w, &s.thread_id)?.ok_or(StoreError::WriteFailed)
        })
    }

    /// The saved working state of a thread.
    pub fn thread_state(&mut self, thread: &str) -> Result<Option<ThreadState>, StoreError> {
        model::id("thread_id", thread)?;
        self.read(|c| state_get(c, thread))
    }

    /// Appends a message. The same message (same id and content) again is a no-op that
    /// returns the stored one; another message with that id is a conflict.
    pub fn message_append(
        &mut self,
        m: &NewMessage,
        now: UtcMillis,
    ) -> Result<Message, StoreError> {
        model::id("message.id", &m.id)?;
        model::id("message.thread_id", &m.thread_id)?;
        model::text("message.body", &m.body, MAX_TEXT_BYTES)?;
        if let Some(a) = &m.attachment {
            model::attachment(a)?;
        }
        self.write(now, |w| {
            require_thread(w, &m.thread_id)?;
            // One primary-key lookup, not a scan of the thread.
            if let Some(x) = message_get(w, &m.id)? {
                if x.thread_id == m.thread_id
                    && x.attempt_id.is_none()
                    && x.kind == m.kind
                    && x.body == m.body
                    && x.attachment == m.attachment
                    && x.status == m.status
                {
                    w.unchanged();
                    return Ok(x);
                }
                return Err(StoreError::Conflict {
                    detail: "another message has this identifier",
                });
            }
            append_message(w, m, None, now)
        })
    }

    /// Saves a reply that is still arriving, or its end: the first call appends it, a later
    /// one replaces the text of the same reply while it is `interrupted`. A finished reply is
    /// never replaced ([`StoreError::Conflict`]), so a late part cannot undo the end.
    pub fn message_reply_save(
        &mut self,
        m: &NewMessage,
        now: UtcMillis,
    ) -> Result<Message, StoreError> {
        model::id("message.id", &m.id)?;
        model::id("message.thread_id", &m.thread_id)?;
        model::text("message.body", &m.body, MAX_TEXT_BYTES)?;
        if let Some(a) = &m.attachment {
            model::attachment(a)?;
        }
        self.write(now, |w| {
            require_thread(w, &m.thread_id)?;
            let Some(x) = message_get(w, &m.id)? else {
                return append_message(w, m, None, now);
            };
            if x.thread_id != m.thread_id
                || x.kind != MessageKind::Tutor
                || m.kind != MessageKind::Tutor
                || x.attempt_id.is_some()
                || x.status != MessageStatus::Interrupted
            {
                return Err(StoreError::Conflict {
                    detail: "another message has this identifier",
                });
            }
            let next = Message {
                body: m.body.clone(),
                attachment: m.attachment.clone(),
                status: m.status,
                ..x
            };
            // The same row again: it keeps its place in the conversation and its time.
            w.execute("DELETE FROM message WHERE id=?1", [&m.id])?;
            insert_message(w, &next)?;
            touch_thread(w, &m.thread_id, now)?;
            Ok(next)
        })
    }

    /// Keeps a drawing made in place of visual `index` of a complete reply, over an earlier
    /// one of that place. `visuals` stays as it was, so an app that does not know `redraws`
    /// shows the first drawing. Synced with the message.
    pub fn message_redraw_save(
        &mut self,
        thread: &str,
        message: &str,
        index: usize,
        redraw: &Value,
        now: UtcMillis,
    ) -> Result<Message, StoreError> {
        model::id("message.thread_id", thread)?;
        model::id("message.id", message)?;
        self.write(now, |w| {
            require_thread(w, thread)?;
            let missing = StoreError::NotFound { what: "message" };
            let Some(mut m) = message_get(w, message)?.filter(|m| m.thread_id == thread) else {
                return Err(missing);
            };
            let drawn = m.kind == MessageKind::Tutor && m.status == MessageStatus::Complete;
            let about = m.attachment.as_mut().filter(|_| drawn);
            let Some(about) = about.filter(|a| a["visuals"].get(index).is_some()) else {
                return Err(missing);
            };
            if !about["redraws"].is_object() {
                about["redraws"] = json!({});
            }
            about["redraws"][index.to_string()] = redraw.clone();
            let text = model::attachment(about)?;
            w.execute(
                "UPDATE message SET attachment_json=?2 WHERE id=?1",
                [message, text.as_str()],
            )?;
            touch_thread(w, thread, now)?;
            Ok(m)
        })
    }

    /// Messages of a thread in order.
    pub fn messages(&mut self, thread: &str) -> Result<Vec<Message>, StoreError> {
        model::id("thread_id", thread)?;
        self.read(|c| messages_of(c, thread))
    }

    /// Saves (creates or replaces) a library note.
    pub fn note_save(&mut self, n: &Note, now: UtcMillis) -> Result<Note, StoreError> {
        self.note_save_over(n, None, now)
    }

    /// [`Store::note_save`] over the text `base` the screen started from. A text that came
    /// from another device meanwhile stays beside the saved one, and the returned note holds
    /// both (docs/sync.md). Without the journal there is no other device: `n` is stored.
    pub fn note_save_over(
        &mut self,
        n: &Note,
        base: Option<&str>,
        now: UtcMillis,
    ) -> Result<Note, StoreError> {
        n.validate()?;
        if let Some(b) = base {
            model::text("note.base", b, MAX_TEXT_BYTES)?;
        }
        self.write(now, |w| {
            if let Some(t) = &n.thread_id {
                require_thread(w, t)?;
            }
            let mut stored = Note {
                updated_utc: now.0,
                ..n.clone()
            };
            if crate::sync::journal_on(w)?
                && let Some(text) =
                    crate::sync::journal::note_edit(w, &n.id, Some(&n.body), base, now)?
            {
                stored.body = text;
                stored.updated_utc = crate::sync::note_time(&crate::sync::note_heads(w, &n.id)?);
            }
            w.execute("DELETE FROM note WHERE id=?1", [&n.id])?;
            insert_note(w, &stored)?;
            Ok(stored)
        })
    }

    /// Deletes a library note. Deleting a missing note is `NotFound`.
    pub fn note_delete(&mut self, id: &str, now: UtcMillis) -> Result<(), StoreError> {
        model::id("note_id", id)?;
        self.write(now, |w| {
            if w.execute("DELETE FROM note WHERE id=?1", [id])? == 0 {
                return Err(StoreError::NotFound { what: "note" });
            }
            Ok(())
        })
    }

    /// [`Store::note_delete`] over the text `base` the screen showed. A text that came from
    /// another device meanwhile was not seen: it stays, and the note that is left is returned.
    pub fn note_delete_over(
        &mut self,
        id: &str,
        base: Option<&str>,
        now: UtcMillis,
    ) -> Result<Option<Note>, StoreError> {
        model::id("note_id", id)?;
        if let Some(b) = base {
            model::text("note.base", b, MAX_TEXT_BYTES)?;
        }
        self.write(now, |w| {
            let here = notes_all(w)?.into_iter().find(|n| n.id == id);
            let Some(mut note) = here else {
                // With `base` the learner saw a note that another device deleted since.
                return match base {
                    Some(_) => Ok(None),
                    None => Err(StoreError::NotFound { what: "note" }),
                };
            };
            if base.is_some()
                && crate::sync::journal_on(w)?
                && let Some(text) = crate::sync::journal::note_edit(w, id, None, base, now)?
            {
                note.body = text;
                note.updated_utc = crate::sync::note_time(&crate::sync::note_heads(w, id)?);
                w.execute("DELETE FROM note WHERE id=?1", [id])?;
                insert_note(w, &note)?;
                return Ok(Some(note));
            }
            w.execute("DELETE FROM note WHERE id=?1", [id])?;
            Ok(None)
        })
    }

    /// Every library note, most recent first.
    pub fn notes(&mut self) -> Result<Vec<Note>, StoreError> {
        self.read(notes_all)
    }

    /// Effective preferences (defaults where nothing is set).
    pub fn preferences(&mut self) -> Result<Preferences, StoreError> {
        self.read(|c| Ok(effective(&preferences_set(c)?)))
    }

    /// Changes some preferences and returns the effective values.
    pub fn preferences_update(
        &mut self,
        p: &PreferencePatch,
        now: UtcMillis,
    ) -> Result<Preferences, StoreError> {
        p.validate()?;
        self.write(now, |w| {
            write_preferences(w, p)?;
            Ok(effective(&preferences_set(w)?))
        })
    }
}
