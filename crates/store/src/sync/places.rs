//! Folders, places, names and goals in the journal (docs/sync.md). All of them are
//! last-writer registers, so an app that does not know them keeps them in `sync_field` and
//! passes them on (Versions); a value this build cannot read stays in its register too.
//!
//! Registers: `thread`: `place` (`{subject, folder_id}`, the learner's choice as one value)
//! and `label` (`{subject, words}`, what the naming model said; never over a choice);
//! `folder`: `created`, `name`, `subject`, `test_date`, `deleted`; `goal`: `created`,
//! `name`, `about`, `subject`, `folder`, `steps`, `deleted`, and per step `known:<step>` and
//! `thread:<step>`, so that two devices can mark two steps.
//!
//! A register is written over only when the learner changes that very field. A value this
//! build cannot read shows as an empty field, and a row that still holds the empty field was
//! not changed ([`Recorder::set`]). A name and the steps cannot be empty: what the row held
//! before stands in for them, and [`claim`] says when the learner changed one.

use atlas_core::goals::{StepDraft, check_about, check_goal_name, check_steps};
use atlas_core::model::UtcMillis;
use atlas_core::places::{LocalDate, PlaceError, Subject, check_folder, check_words};
use rusqlite::{Connection, TransactionBehavior};
use serde_json::{Value, json};

use super::journal::{Origin, clear_marks, outbox, set_if_new};
use super::*;
use crate::goals::{check_row, goal_row, write_goal};
use crate::model::{self, ThreadSummary};
use crate::places::{self, Columns, Folder, columns, folder_row, write_columns, write_folder};
use atlas_core::board::{GoalRow, StepRow};

/// Set by migration 11: registers that came before this build knew them wait for their rows.
const UNSETTLED: &str = "places_unsettled";
/// Largest value of one of these registers, as JSON bytes.
const MAX_VALUE_BYTES: usize = 64 * 1024;

/// Whether a value may enter its register. Only the form is checked here: what a later
/// build writes differently is kept and not shown, so it never stops the sync.
pub(super) fn field_ok(kind: &str, id: &str, field: &str, v: &Value) -> bool {
    let ours = matches!(kind, "folder" | "goal")
        || (kind == "thread" && matches!(field, "place" | "label"));
    if !ours {
        return true;
    }
    model::id("sync event", id).is_ok()
        && atlas_core::limits::check_json_limits(&v.to_string(), MAX_VALUE_BYTES, 8).is_ok()
        && (field != "deleted" || v == &Value::Bool(true))
}

/// The subject of a register. One of a later build, in whatever form, is `other`.
fn subject(v: &Value) -> Subject {
    v.as_str().map_or(Subject::Other, places::subject_of)
}

/// An identifier or none; what is neither reads as none.
fn optional_id(v: &Value) -> Option<String> {
    let id = v.as_str().filter(|s| model::id("id", s).is_ok());
    id.map(str::to_owned)
}

/// The place in a register; none when there is none, or none this build can read.
fn read_place(v: &Value) -> Option<(Subject, Option<String>)> {
    let folder = &v["folder_id"];
    let folder_id = optional_id(folder);
    (v["subject"].is_string() && (folder.is_null() || folder_id.is_some()))
        .then(|| (subject(&v["subject"]), folder_id))
}

/// The same of a name of the model.
fn read_label(v: &Value) -> Option<(Subject, Vec<String>)> {
    let words: Vec<String> = serde_json::from_value(v["words"].clone()).ok()?;
    check_words(&words).ok()?;
    let named = v["subject"].is_string();
    named.then(|| (subject(&v["subject"]), words))
}

fn read_date(v: &Value) -> Option<String> {
    let date = v.as_str().filter(|d| LocalDate::parse(d).is_some());
    date.map(str::to_owned)
}

fn read_about(v: &Value) -> String {
    let line = v.as_str().filter(|s| check_about(s).is_ok());
    line.unwrap_or_default().to_owned()
}

/// A line that must not be empty: `None` when this build cannot read it.
fn read_name(v: &Value, check: fn(&str) -> Result<(), PlaceError>) -> Option<String> {
    v.as_str().filter(|s| check(s).is_ok()).map(str::to_owned)
}

fn folder_name(s: &str) -> Result<(), PlaceError> {
    check_folder(s, None).map(|_| ())
}

fn read_steps(v: &Value) -> Option<Vec<StepDraft>> {
    let steps: Vec<StepDraft> = serde_json::from_value(v.clone()).ok()?;
    check_steps(&steps).is_ok().then_some(steps)
}

/// A field that cannot be empty, from its register: `None` without a register (the row is
/// not complete yet), and what the row held (`before`) when it cannot be read.
fn or_before<T>(
    v: Option<Value>,
    read: impl Fn(&Value) -> Option<T>,
    before: Option<T>,
) -> Option<T> {
    v.and_then(|v| read(&v).or(before))
}

fn value(c: &Connection, kind: &str, id: &str, f: &str) -> Result<Option<Value>, StoreError> {
    Ok(field_get(c, kind, id, f)?.map(|x| x.1))
}

/// The learner changed a field that cannot be empty. Written at once: when the register
/// cannot be read, [`Recorder::set`] cannot tell a change from what stood in for it.
pub(crate) fn claim(
    c: &Connection,
    key: (&str, &str, &str),
    to: Value,
    now: UtcMillis,
) -> Result<(), StoreError> {
    if journal_on(c)? {
        set_if_new(c, key, to, Origin::Live, 0, now)?;
    }
    Ok(())
}

/// Whether the naming model of a later build has named the topic in a form this build
/// cannot show.
pub(crate) fn named_unreadably(c: &Connection, thread: &str) -> Result<bool, StoreError> {
    let label = value(c, "thread", thread, "label")?;
    Ok(label.is_some_and(|v| !v.is_null() && read_label(&v).is_none()))
}

/// Records the change of one field of a row. `read` says what this build makes of a register:
/// when that is what the row holds already, the register is not touched, so the value of a
/// later build that is shown as something simpler is not written over.
#[derive(Clone, Copy)]
struct Recorder<'a> {
    c: &'a Connection,
    kind: &'a str,
    id: &'a str,
    origin: Origin,
    at: i64,
    now: UtcMillis,
}

impl Recorder<'_> {
    fn set<T: PartialEq>(
        &self,
        field: &str,
        here: &T,
        to: Value,
        read: impl Fn(&Value) -> T,
    ) -> Result<(), StoreError> {
        if value(self.c, self.kind, self.id, field)?.is_some_and(|v| read(&v) == *here) {
            return Ok(());
        }
        let key = (self.kind, self.id, field);
        set_if_new(self.c, key, to, self.origin, self.at, self.now)?;
        Ok(())
    }

    /// [`Recorder::set`] for a field that cannot be empty: a register that cannot be read
    /// is left to [`claim`].
    fn set_required<T: PartialEq + Clone>(
        &self,
        field: &str,
        here: &T,
        to: Value,
        read: impl Fn(&Value) -> Option<T>,
    ) -> Result<(), StoreError> {
        self.set(field, here, to, |v| read(v).unwrap_or_else(|| here.clone()))
    }

    /// The row is here although the registers call it deleted: it was made again, or came
    /// with a backup. A name written now brings it back everywhere.
    fn revive(&self, name: &str) -> Result<(), StoreError> {
        if alive(self.c, self.kind, self.id)? {
            return Ok(());
        }
        let hlc = tick(self.c, self.now)?;
        field_set(self.c, self.kind, self.id, "name", &hlc, &json!(name))?;
        outbox(self.c, self.kind, self.id, "name", self.now)
    }

    /// The row is gone: a tombstone, unless the registers never knew it.
    fn bury(&self) -> Result<(), StoreError> {
        if field_get(self.c, self.kind, self.id, "created")?.is_none()
            || !alive(self.c, self.kind, self.id)?
        {
            return Ok(());
        }
        let hlc = tick(self.c, self.now)?;
        let yes = Value::Bool(true);
        field_set(self.c, self.kind, self.id, "deleted", &hlc, &yes)?;
        outbox(self.c, self.kind, self.id, "deleted", self.now)
    }
}

/// Whether a folder or goal is there: any change after its deletion brings it back.
fn alive(c: &Connection, kind: &str, id: &str) -> Result<bool, StoreError> {
    let Some((dead, _)) = field_get(c, kind, id, "deleted")? else {
        return Ok(true);
    };
    Ok(c.query_row(
        "SELECT EXISTS(SELECT 1 FROM sync_field WHERE kind=?1 AND id=?2 AND field<>'deleted' AND hlc>?3)",
        [kind, id, dead.as_str()],
        |r| r.get(0),
    )?)
}

// ---------------------------------------------------------------- topics

/// Records the place and the name of a topic. Without one here, a register that has one is
/// emptied only when this device knew the topic before: it was opened afresh after its
/// deletion (`afresh`), and a fresh topic has no place anywhere. One this build cannot read
/// shows as none all the time, so only `afresh` empties it.
pub(super) fn record_columns(
    c: &Connection,
    id: &str,
    origin: Origin,
    afresh: bool,
    at: i64,
    now: UtcMillis,
) -> Result<(), StoreError> {
    let k = columns(c, id)?;
    let r = Recorder {
        c,
        kind: "thread",
        id,
        origin,
        at,
        now,
    };
    let clear = |field: &str, readable: fn(&Value) -> bool| -> Result<(), StoreError> {
        let known = value(c, "thread", id, field)?
            .is_some_and(|v| !v.is_null() && (afresh || readable(&v)));
        if origin == Origin::Live && known && !is_local(c, "thread", id)? {
            set_if_new(c, ("thread", id, field), Value::Null, origin, at, now)?;
        }
        Ok(())
    };
    match &k.chosen {
        Some(here) => {
            let to = json!({"subject": here.0, "folder_id": here.1});
            r.set("place", &Some(here.clone()), to, read_place)?;
        }
        None => clear("place", |v| read_place(v).is_some())?,
    }
    match &k.label {
        Some(here) => {
            let to = json!({"subject": here.0, "words": here.1});
            r.set("label", &Some(here.clone()), to, read_label)
        }
        None => clear("label", |v| read_label(v).is_some()),
    }
}

/// Writes the place and the name of a topic from its registers, when there are any.
pub(super) fn settle_columns(c: &Connection, id: &str) -> Result<(), StoreError> {
    let here = columns(c, id)?;
    let next = Columns {
        chosen: match value(c, "thread", id, "place")? {
            Some(v) => read_place(&v),
            None => here.chosen,
        },
        label: match value(c, "thread", id, "label")? {
            Some(v) => read_label(&v),
            None => here.label,
        },
    };
    write_columns(c, id, &next)
}

/// Before the title of the naming model replaces the first one: its clock is the next after
/// that of the title it replaces, not now, so a name the learner gave on another device in
/// the meantime stays.
pub(crate) fn title_from_label(
    c: &Connection,
    t: &ThreadSummary,
    title: &str,
) -> Result<(), StoreError> {
    if !journal_on(c)? {
        return Ok(());
    }
    let (ms, n) = match field_get(c, "thread", &t.id, "title")? {
        Some((h, _)) => (h.ms(), h.n()),
        None => (t.created_utc, 0),
    };
    let hlc = Hlc::new(ms, n.saturating_add(1), &device(c)?);
    observe(c, &hlc)?;
    field_set(c, "thread", &t.id, "title", &hlc, &json!(title))?;
    // The time only says how long a row has waited, which matters for messages alone.
    outbox(c, "thread", &t.id, "title", UtcMillis(t.updated_utc))
}

// ---------------------------------------------------------------- folders

pub(super) fn record_folder(
    c: &Connection,
    id: &str,
    origin: Origin,
    now: UtcMillis,
) -> Result<(), StoreError> {
    let r = |at| Recorder {
        c,
        kind: "folder",
        id,
        origin,
        at,
        now,
    };
    let Some((f, there)) = folder_row(c, id)? else {
        // A backup that replaces everything forgets the journal too, so this is not reached
        // by a deletion of the learner, which keeps the row.
        return r(0).bury();
    };
    let r = r(f.created_utc);
    let created = json!(f.created_utc);
    r.set_required("created", &f.created_utc, created, Value::as_i64)?;
    // Also of a deleted folder: its topics are shown under it.
    r.set("subject", &f.subject, json!(f.subject), subject)?;
    if !there {
        return r.bury();
    }
    let name = |v: &Value| read_name(v, folder_name);
    r.set_required("name", &f.name, json!(f.name), name)?;
    r.set("test_date", &f.test_date, json!(f.test_date), read_date)?;
    r.revive(&f.name)
}

/// Writes the row of a folder from its registers once they are all here.
pub(super) fn settle_folder(c: &Connection, id: &str) -> Result<(), StoreError> {
    let get = |f: &str| value(c, "folder", id, f);
    let there = alive(c, "folder", id)?;
    if !there && is_local(c, "folder", id)? {
        return Ok(());
    }
    let before = folder_row(c, id)?;
    let old = before.as_ref().map(|(f, _)| f);
    let created = or_before(get("created")?, Value::as_i64, old.map(|f| f.created_utc));
    let (Some(created_utc), Some(subject)) = (created, get("subject")?) else {
        return Ok(());
    };
    // A deleted row has no name to stand in.
    let named = old.map(|f| f.name.clone()).filter(|n| !n.is_empty());
    let name = or_before(get("name")?, |v| read_name(v, folder_name), named);
    if there && name.is_none() {
        return Ok(());
    }
    let f = Folder {
        id: id.to_owned(),
        name: name.filter(|_| there).unwrap_or_default(),
        subject: self::subject(&subject),
        test_date: get("test_date")?
            .filter(|_| there)
            .and_then(|v| read_date(&v)),
        created_utc,
    };
    if before != Some((f.clone(), there)) {
        write_folder(c, &f, there)?;
    }
    Ok(())
}

// ---------------------------------------------------------------- goals

fn known_field(step: &str) -> String {
    format!("known:{step}")
}

fn thread_field(step: &str) -> String {
    format!("thread:{step}")
}

fn read_known(v: &Value) -> bool {
    v.as_bool().unwrap_or(false)
}

pub(super) fn record_goal(
    c: &Connection,
    id: &str,
    origin: Origin,
    now: UtcMillis,
) -> Result<(), StoreError> {
    let mut r = Recorder {
        c,
        kind: "goal",
        id,
        origin,
        at: 0,
        now,
    };
    let Some(g) = goal_row(c, id)? else {
        return r.bury();
    };
    r.at = g.created_utc;
    let created = json!(g.created_utc);
    r.set_required("created", &g.created_utc, created, Value::as_i64)?;
    let name = |v: &Value| read_name(v, check_goal_name);
    r.set_required("name", &g.name, json!(g.name), name)?;
    r.set("about", &g.about, json!(g.about), read_about)?;
    r.set("subject", &g.subject, json!(g.subject), subject)?;
    r.set("folder", &g.folder_id, json!(g.folder_id), optional_id)?;
    let steps: Vec<StepDraft> = g.steps.iter().map(|s| s.step.clone()).collect();
    r.set_required("steps", &steps, json!(steps), read_steps)?;
    for s in &g.steps {
        // What the learner never marked says nothing over another device's mark.
        let field = known_field(&s.step.id);
        if s.known || value(c, "goal", id, &field)?.is_some() {
            r.set(&field, &s.known, json!(s.known), read_known)?;
        }
        let field = thread_field(&s.step.id);
        if s.thread_id.is_some() || value(c, "goal", id, &field)?.is_some() {
            r.set(&field, &s.thread_id, json!(s.thread_id), optional_id)?;
        }
    }
    r.revive(&g.name)
}

/// Writes the row of a goal from its registers once they are all here.
pub(super) fn settle_goal(c: &Connection, id: &str) -> Result<(), StoreError> {
    if !alive(c, "goal", id)? {
        if !is_local(c, "goal", id)? {
            c.execute("DELETE FROM goal WHERE id=?1", [id])?;
        }
        return Ok(());
    }
    let get = |f: &str| value(c, "goal", id, f);
    let before = goal_row(c, id)?;
    let old = before.as_ref();
    let old_steps = old.map(|g| g.steps.iter().map(|s| s.step.clone()).collect());
    let created = or_before(get("created")?, Value::as_i64, old.map(|g| g.created_utc));
    let name = |v: &Value| read_name(v, check_goal_name);
    let name = or_before(get("name")?, name, old.map(|g| g.name.clone()));
    let steps = or_before(get("steps")?, read_steps, old_steps);
    let (Some(steps), Some(created_utc), Some(subject), Some(name)) =
        (steps, created, get("subject")?, name)
    else {
        return Ok(());
    };
    let mut rows = Vec::with_capacity(steps.len());
    for step in steps {
        let known = get(&known_field(&step.id))?;
        let thread_id = get(&thread_field(&step.id))?;
        rows.push(StepRow {
            step,
            known: known.as_ref().is_some_and(read_known),
            thread_id: thread_id.as_ref().and_then(optional_id),
        });
    }
    let g = GoalRow {
        id: id.to_owned(),
        name,
        about: get("about")?.as_ref().map(read_about).unwrap_or_default(),
        subject: self::subject(&subject),
        folder_id: get("folder")?.as_ref().and_then(optional_id),
        created_utc,
        steps: rows,
    };
    if check_row(&g).is_ok() && before.as_ref() != Some(&g) {
        write_goal(c, &g)?;
    }
    Ok(())
}

// ---------------------------------------------------------------- after an update

/// Shows what other devices sent while this one ran a build that only kept it. Runs once,
/// when the store is opened after migration 11, before anything can be written: otherwise a
/// row without a place would look like one the learner took out.
pub(crate) fn settle_after_update(conn: &mut Connection) -> Result<(), StoreError> {
    if meta(conn, UNSETTLED)?.is_none() {
        return Ok(());
    }
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    for id in ids(
        &tx,
        "SELECT DISTINCT id FROM sync_field WHERE kind='folder'",
        [],
    )? {
        settle_folder(&tx, &id)?;
    }
    for id in ids(
        &tx,
        "SELECT DISTINCT id FROM sync_field WHERE kind='goal'",
        [],
    )? {
        settle_goal(&tx, &id)?;
    }
    for id in ids(
        &tx,
        "SELECT DISTINCT id FROM sync_field WHERE kind='thread' AND field IN('place','label')
           AND id IN (SELECT id FROM thread)",
        [],
    )? {
        settle_columns(&tx, &id)?;
    }
    tx.execute("DELETE FROM sync_meta WHERE key=?1", [UNSETTLED])?;
    clear_marks(&tx)?;
    tx.commit()?;
    Ok(())
}
