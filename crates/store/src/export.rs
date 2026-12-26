//! JSON export (docs/export-schema.md) and restore with preview.
//!
//! Restore is two steps. `stage_restore` parses a backup with limits, checks format,
//! version and digest, and loads it into an in-memory staging store, where every snapshot
//! is re-validated by the core and every reference by SQLite's own constraints. The preview
//! compares the staging store with the current one. `restore` then applies one choice:
//! keep current (nothing changes), merge (add only what is missing) or replace (the backup
//! becomes the whole state, after a safety copy of the current database).

mod kept;
mod marks;
mod places;
mod read;

use std::collections::{BTreeMap, BTreeSet};

use atlas_core::digest::sha256_hex;
use atlas_core::evidence::AnswerEvidence;
use atlas_core::model::UtcMillis;
use atlas_core::pack::Pack;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::device;
use crate::learning::{self, LoadedRun};
use crate::marks::{TaskMark, marks_all};
use crate::model::*;
use crate::restore_session;
use crate::study::{self, EvidenceRecord, ReviewAnswerRecord};
use crate::threads;
use crate::typed;
use crate::{FailPoint, SCHEMA_VERSION, Store, StoreError, Tx, inventory};

pub use kept::KeptAttempt;
use kept::kept_attempts;
pub(crate) use kept::{attempt_kept, insert_kept};
pub use places::{ExportLabel, ExportPlace, ExportPlaces, ThreadPlaces};
use read::excess;
pub use read::parse_export;

/// `format` of every export (the name from before the rename: files refer to it) file.
pub const EXPORT_FORMAT: &str = "atlas-export";
/// Newest export format version this build writes and reads. Version 2 (stage 04) adds
/// `review_answers` and `evidence`; both are omitted when empty, so a version 1 file reads
/// (and digest-checks) as version 2 data without them. Version 3 (stage MVP) adds
/// `ui_state`, omitted when empty, so versions 1 and 2 read as version 3 data without it.
/// Version 4 (MVP v2) adds `pinned` and `chat_mode` of a thread, the `locale` preference and
/// `kept_attempts`, each left out at its default, so older files read the same way.
/// Version 5 is version 4 with something older builds cannot read (`crate::typed`): a typed
/// text answer, a task with variants, a review answer to one, an opened solution behind a
/// card. Version 6 adds `places`: folders, the places and names of topics, goals. Version 7
/// adds `task_marks` and may hold an "I don't know" of the review. A file is
/// written as the lowest version that holds its data, so older builds restore what they can.
pub const EXPORT_VERSION: u32 = 7;
/// Version of a backup with `places` and nothing of version 7.
pub const PLACES_EXPORT_VERSION: u32 = 6;
/// The store schema a version 6 file names.
pub const PLACES_SCHEMA: u32 = 11;
/// Version of a backup with a typed answer or its like and no `places`.
pub const TYPED_EXPORT_VERSION: u32 = 5;
/// The store schema a version 5 file names.
pub const TYPED_SCHEMA: u32 = 10;
/// Version of a backup that older builds restore.
pub const PLAIN_EXPORT_VERSION: u32 = 4;
/// The store schema a version 4 file names: the lowest one whose build reads all of it.
pub const PLAIN_SCHEMA: u32 = 9;
/// Largest backup file written or read, in bytes. Several years of heavy use pass 32 MiB,
/// the limit of earlier builds (which refuse such a file). A file is read whole into memory
/// and a prepared one costs many times its size there, so the limit stays close to what a
/// real history needs.
pub const MAX_EXPORT_BYTES: usize = 96 * 1024 * 1024;
/// Deepest JSON nesting accepted in a backup.
pub const MAX_EXPORT_DEPTH: usize = 32;
/// Most values (list items, object members, lists and objects) in a backup. Parts of a file
/// are free JSON, held as a tree that costs far more memory than the text: a long list of
/// zeros or of small objects would take gigabytes before any check could refuse it. A
/// backup of several years of heavy use (62 MiB) holds 1.1 million values.
pub const MAX_EXPORT_VALUES: usize = 6_000_000;
/// Most objects in a backup; each one is hundreds of bytes in memory. The same backup of
/// heavy use holds 180 thousand.
pub const MAX_EXPORT_OBJECTS: usize = 1_000_000;
/// Most conflicting identifiers listed per kind in a preview.
pub const MAX_LISTED_CONFLICTS: usize = 50;

/// The export file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportFile {
    /// Always [`EXPORT_FORMAT`].
    pub format: String,
    /// Format version.
    pub version: u32,
    /// Store schema the export was written from (information only).
    pub schema: u32,
    /// Export time, UTC milliseconds.
    pub exported_utc: i64,
    /// SHA-256 (lowercase hex) of the compact JSON of `data` as this build writes it.
    pub digest: String,
    /// The learner's data.
    pub data: ExportData,
}

/// Everything the store holds for the learner. Credentials are never part of it (D-32).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportData {
    /// Threads.
    pub threads: Vec<ThreadSummary>,
    /// Working state per thread (private note, draft, scene, view).
    pub thread_states: Vec<ThreadState>,
    /// Messages.
    pub messages: Vec<Message>,
    /// Library notes.
    pub notes: Vec<Note>,
    /// Packs referenced by sessions and runs, with their canonical body.
    pub packs: Vec<ExportPack>,
    /// Learning sessions with their core snapshot (attempts live inside it).
    pub sessions: Vec<ExportSession>,
    /// Assessment runs with their core snapshot.
    pub assessment_runs: Vec<ExportRun>,
    /// Review memory per skill.
    pub reviews: Vec<ExportReview>,
    /// The plan book (`{"revisions": [...], "active": n}`).
    pub plan: Value,
    /// Preferences that are set; absent ones are at their default.
    pub preferences: PreferencePatch,
    /// Review answers from the review queue (version 2; omitted when empty).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub review_answers: Vec<ReviewAnswerRecord>,
    /// Reasoning and confidence per answer (version 2; omitted when empty).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence: Vec<EvidenceRecord>,
    /// Working state of screens that keep their own (the Studio), by key (version 3;
    /// omitted when empty).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ui_state: BTreeMap<String, String>,
    /// Attempts whose thread was deleted while a review card still refers to them
    /// (version 4; omitted when empty).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kept_attempts: Vec<KeptAttempt>,
    /// Folders, places, names and goals (version 6; omitted when empty).
    #[serde(default, skip_serializing_if = "ExportPlaces::is_empty")]
    pub places: ExportPlaces,
    /// Tasks taken out of the review, or put back (version 7; omitted when empty).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub task_marks: Vec<TaskMark>,
}

/// A pack in an export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportPack {
    /// Pack identifier.
    pub id: String,
    /// Revision.
    pub rev: u32,
    /// SHA-256 of the canonical JSON.
    pub digest: String,
    /// Canonical JSON of the pack.
    pub body: String,
}

/// A session in an export.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportSession {
    /// Thread.
    pub thread_id: String,
    /// Start time, UTC milliseconds.
    pub started_utc: i64,
    /// The core snapshot.
    pub snapshot: Value,
}

/// An assessment run in an export.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportRun {
    /// Thread, if any.
    pub thread_id: Option<String>,
    /// Pack the items came from, if any.
    pub pack: Option<(String, u32)>,
    /// Learning session the run belongs to, if any.
    #[serde(default)]
    pub session_id: Option<String>,
    /// Last change, UTC milliseconds.
    pub updated_utc: i64,
    /// The core snapshot.
    pub snapshot: Value,
}

/// Review memory in an export.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportReview {
    /// Skill key (`pack/task`).
    pub skill: String,
    /// Due time, UTC milliseconds.
    pub due_utc: i64,
    /// Scheduler state.
    pub memory: Value,
    /// Attempt that produced it.
    pub last_attempt: String,
}

/// What restore does with the current data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RestoreMode {
    /// Nothing changes.
    Keep,
    /// Keep everything here and add only what is missing (whole threads, notes, runs, plan
    /// if there is none, preferences that are not set).
    Merge,
    /// The backup becomes the whole state; preferences it does not set return to their
    /// defaults. A copy of the current database is written first.
    Replace,
}

/// Identifiers present in both stores with different content.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Conflicts {
    /// Total number of conflicting objects.
    pub total: u32,
    /// Threads (with everything they own) that differ, up to [`MAX_LISTED_CONFLICTS`].
    pub threads: Vec<String>,
    /// Library notes that differ.
    pub notes: Vec<String>,
    /// Assessment runs without a thread that differ.
    pub runs: Vec<String>,
    /// Packs refused by the built-in policy, and stored packs with the same ID and
    /// revision but another digest.
    pub packs: Vec<String>,
    /// Preferences set in both to different values.
    pub preferences: Vec<&'static str>,
    /// Both hold a plan and the plans differ.
    pub plan: bool,
    /// Review answers under an event both hold with another record.
    pub review_answers: Vec<String>,
    /// Evidence keys (`attempt:<id>`, `run:<id>:<item>`) both hold with other values; an
    /// answer or run already listed above is not listed twice.
    pub evidence: Vec<String>,
    /// Folders that differ.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub folders: Vec<String>,
    /// Goals that differ.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub goals: Vec<String>,
}

/// Prefix of built-in pack identifiers. A backup cannot add or change packs in it beyond
/// what [`pack_policy`] allows.
pub const RESERVED_PACK_PREFIX: &str = "atlas.";

/// Built-in pack digests by identifier and revision.
pub(crate) type Builtins = BTreeMap<String, BTreeMap<u32, String>>;

const BUILTIN_CONFLICT: StoreError = StoreError::Conflict {
    detail: "the backup carries a built-in pack that differs from this build's",
};

/// After a merge or replace every built-in pack this build ships must still be stored
/// with its own body; anything else rolls the restore back.
fn reassert_builtins(w: &Tx<'_>, shipped: &[Pack]) -> Result<(), StoreError> {
    for p in shipped {
        learning::put_pack(w, p)?;
    }
    Ok(())
}

/// A pack the backup would add to this store.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NewPack {
    /// Pack identifier.
    pub id: String,
    /// Revision.
    pub rev: u32,
    /// SHA-256 of the canonical JSON.
    pub digest: String,
    /// The pack's title (untrusted text: render it as text).
    pub title: String,
    /// False when the built-in pack policy refuses it (merge and replace are refused).
    pub allowed: bool,
}

/// What the restore dialog shows before the learner chooses.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RestorePreview {
    /// Pass back to `restore`; a stale token (the store changed meanwhile) is refused.
    pub token: String,
    /// When the backup was written, UTC milliseconds.
    pub exported_utc: i64,
    /// Store schema the backup came from.
    pub schema: u32,
    /// What is here now.
    pub current: Inventory,
    /// What the backup holds.
    pub incoming: Inventory,
    /// What a merge would add.
    pub merge_adds: Inventory,
    /// Conflicting objects, including packs the built-in policy refuses.
    pub conflicts: Conflicts,
    /// Packs the backup would add (referenced by its records, not stored here).
    pub new_packs: Vec<NewPack>,
    /// Stored learner packs (`id@rev`) a replace overwrites with the backup's body. Merge
    /// is refused while any exist.
    pub replaced_packs: Vec<String>,
}

/// The result of a restore.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RestoreReceipt {
    /// The mode applied.
    pub mode: RestoreMode,
    /// Whether anything changed.
    pub changed: bool,
    /// File name of the safety copy in `backups/` (replace on a file-backed store).
    pub safety_copy: Option<String>,
    /// What the store holds afterwards.
    pub inventory: Inventory,
}

/// A validated backup waiting for the learner's choice.
#[derive(Debug)]
pub struct StagedRestore {
    data: ExportData,
    file_digest: String,
    exported_utc: i64,
    schema: u32,
    incoming: Inventory,
}

impl StagedRestore {
    /// What the backup holds.
    pub fn incoming(&self) -> &Inventory {
        &self.incoming
    }
}

fn bad(detail: &'static str) -> StoreError {
    StoreError::NotBackup { detail }
}

/// Digest of the data as this build serializes it.
fn data_digest(data: &ExportData) -> Result<String, StoreError> {
    atlas_core::digest::sha256_hex_json(data).map_err(|_| StoreError::WriteFailed)
}

impl ExportData {
    /// The `digest` an export file carries for this data.
    pub fn digest(&self) -> Result<String, StoreError> {
        data_digest(self)
    }
}

/// The version a backup of this data is written as.
fn version_of(data: &ExportData) -> u32 {
    let unknown = data.review_answers.iter().any(typed::unknown_in_answer)
        || data.kept_attempts.iter().any(typed::unknown_in_kept);
    if unknown || !data.task_marks.is_empty() {
        return EXPORT_VERSION;
    }
    if !data.places.is_empty() {
        return PLACES_EXPORT_VERSION;
    }
    let typed = data.packs.iter().any(|p| typed::in_pack(&p.body))
        || data.review_answers.iter().any(typed::in_answer)
        || data.kept_attempts.iter().any(typed::in_kept)
        || typed::in_record(data);
    if typed {
        TYPED_EXPORT_VERSION
    } else {
        PLAIN_EXPORT_VERSION
    }
}

fn reviews_all(c: &Connection) -> Result<Vec<ExportReview>, StoreError> {
    let mut st =
        c.prepare("SELECT skill, due_utc, memory_json, last_attempt FROM review ORDER BY skill")?;
    let rows = st
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    rows.into_iter()
        .map(|(skill, due_utc, memory, last_attempt)| {
            Ok(ExportReview {
                skill,
                due_utc,
                memory: threads::json(&memory)?,
                last_attempt,
            })
        })
        .collect()
}

/// Reads every record of a store into export data.
pub(crate) fn collect(c: &Connection) -> Result<ExportData, StoreError> {
    collect_with(c, || {})
}

/// [`collect`] with a call after the first table, where a test writes from elsewhere.
fn collect_with(c: &Connection, mid: impl FnOnce()) -> Result<ExportData, StoreError> {
    let threads = threads::threads_all(c, true)?;
    mid();
    let mut thread_states = Vec::new();
    let mut messages = Vec::new();
    for t in &threads {
        if let Some(s) = threads::state_get(c, &t.id)? {
            thread_states.push(s);
        }
        messages.extend(threads::messages_of(c, &t.id)?);
    }
    let mut sessions = Vec::new();
    let mut used_packs = BTreeSet::new();
    {
        let mut st = c.prepare("SELECT id FROM session ORDER BY started_utc, id")?;
        let ids: Vec<String> = st
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for id in ids {
            let l = learning::load_session(c, &id)?;
            used_packs.insert((l.pack.id().as_str().to_owned(), l.pack.rev().0));
            sessions.push(ExportSession {
                thread_id: l.thread_id,
                started_utc: l.started_utc,
                snapshot: serde_json::to_value(&l.session).map_err(|_| StoreError::WriteFailed)?,
            });
        }
    }
    let mut assessment_runs = Vec::new();
    {
        let mut st = c.prepare("SELECT id FROM assessment_run ORDER BY updated_utc, id")?;
        let ids: Vec<String> = st
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for id in ids {
            let l = learning::load_run(c, &id)?;
            if let Some(p) = &l.pack {
                used_packs.insert(p.clone());
            }
            for src in l.run.sources().into_iter().flatten() {
                used_packs.insert((src.pack.as_str().to_owned(), src.rev.0));
            }
            assessment_runs.push(ExportRun {
                thread_id: l.thread_id,
                session_id: l.session_id,
                pack: l.pack,
                updated_utc: l.updated_utc,
                snapshot: serde_json::to_value(&l.run).map_err(|_| StoreError::WriteFailed)?,
            });
        }
    }
    let review_answers = study::review_answers_all(c)?;
    for r in &review_answers {
        used_packs.insert(r.pack.clone());
    }
    let kept_attempts = kept_attempts(c)?;
    for a in &kept_attempts {
        used_packs.insert(a.pack.clone());
    }
    let mut packs = Vec::new();
    for (id, rev) in used_packs {
        let p = learning::load_pack(c, &id, rev)?;
        packs.push(ExportPack {
            id,
            rev,
            digest: p.digest().to_owned(),
            body: p.canonical_json(),
        });
    }
    let plan =
        serde_json::to_value(learning::load_plan(c)?).map_err(|_| StoreError::WriteFailed)?;
    Ok(ExportData {
        threads,
        thread_states,
        messages,
        notes: threads::notes_all(c)?,
        packs,
        sessions,
        assessment_runs,
        reviews: reviews_all(c)?,
        plan,
        preferences: threads::preferences_shared(c)?,
        review_answers,
        evidence: study::evidence_all(c)?,
        ui_state: crate::ui_state::all(c)?,
        kept_attempts,
        places: places::collect(c)?,
        task_marks: marks_all(c)?,
    })
}

/// Which records of `data` to insert.
struct Filter {
    threads: Option<BTreeSet<String>>,
    notes: Option<BTreeSet<String>>,
    runs: Option<BTreeSet<String>>,
    reviews: Option<BTreeSet<String>>,
    review_answers: Option<BTreeSet<String>>,
    evidence: Option<BTreeSet<String>>,
    /// Keys of the screens' working state to write (none: every key of the backup).
    ui_state: Option<BTreeSet<String>>,
    /// Folders and goals to write (none: all).
    places: Option<places::Missing>,
    /// Skills whose marks to write (none: all).
    marks: Option<BTreeSet<String>>,
    plan: bool,
    preferences: PreferencePatch,
}

impl Filter {
    /// A merge filter that selects nothing (the backup is already merged).
    fn adds_nothing(&self) -> bool {
        let none = |s: &Option<BTreeSet<String>>| s.as_ref().is_some_and(BTreeSet::is_empty);
        none(&self.threads)
            && none(&self.notes)
            && none(&self.runs)
            && none(&self.reviews)
            && none(&self.review_answers)
            && none(&self.evidence)
            && none(&self.ui_state)
            && none(&self.marks)
            && self.places.as_ref().is_some_and(places::Missing::is_empty)
            && !self.plan
            && self.preferences == PreferencePatch::default()
    }

    fn all(data: &ExportData) -> Filter {
        Filter {
            threads: None,
            notes: None,
            runs: None,
            reviews: None,
            review_answers: None,
            evidence: None,
            ui_state: None,
            places: None,
            marks: None,
            plan: true,
            preferences: data.preferences.clone(),
        }
    }
    /// The kept attempts the selected review cards refer to.
    fn kept<'a>(&self, data: &'a ExportData) -> Vec<&'a KeptAttempt> {
        let cards: BTreeSet<&str> = data
            .reviews
            .iter()
            .filter(|r| self.reviews.as_ref().is_none_or(|s| s.contains(&r.skill)))
            .map(|r| r.last_attempt.as_str())
            .collect();
        let wanted = |a: &&KeptAttempt| cards.contains(a.id.as_str());
        data.kept_attempts.iter().filter(wanted).collect()
    }
    fn thread(&self, id: &str) -> bool {
        self.threads.as_ref().is_none_or(|s| s.contains(id))
    }
}

/// Packs referenced by the records `f` selects: only these are imported.
fn referenced_packs(data: &ExportData, f: &Filter) -> BTreeSet<(String, u32)> {
    let mut out = BTreeSet::new();
    for s in data.sessions.iter().filter(|s| f.thread(&s.thread_id)) {
        let p = &s.snapshot["pack"];
        if let (Some(id), Some(rev)) = (p["id"].as_str(), p["rev"].as_u64()) {
            out.insert((id.to_owned(), u32::try_from(rev).unwrap_or(u32::MAX)));
        }
    }
    for r in &data.assessment_runs {
        let keep = match &r.thread_id {
            Some(t) => f.thread(t),
            None => f.runs.as_ref().is_none_or(|s| s.contains(&run_id(r))),
        };
        if keep && let Some(p) = &r.pack {
            out.insert(p.clone());
        }
        // A mixed check names its packs per item.
        if keep {
            for it in r.snapshot["items"].as_array().into_iter().flatten() {
                let p = &it["source"];
                if let (Some(id), Some(rev)) = (p["pack"].as_str(), p["rev"].as_u64()) {
                    out.insert((id.to_owned(), u32::try_from(rev).unwrap_or(u32::MAX)));
                }
            }
        }
    }
    for r in data.review_answers.iter().filter(|r| {
        f.review_answers
            .as_ref()
            .is_none_or(|s| s.contains(&r.client_event))
    }) {
        out.insert(r.pack.clone());
    }
    out.extend(f.kept(data).into_iter().map(|a| a.pack.clone()));
    out
}

/// Whether a backup may bring this pack. Built-in packs (the reserved `atlas.` namespace)
/// are authoritative: a backup may carry one only when its identity, revision and digest
/// equal a built-in this build knows (shipped now, or a retired revision registered with
/// its digest). Any other pack in the namespace is refused: another body at a known
/// revision, an unknown revision (older or newer) or an unknown identifier.
pub(crate) fn pack_policy(
    builtins: &Builtins,
    id: &str,
    rev: u32,
    digest: &str,
) -> Result<(), &'static str> {
    if !id.starts_with(RESERVED_PACK_PREFIX) {
        return Ok(());
    }
    match builtins.get(id).and_then(|revs| revs.get(&rev)) {
        Some(d) if d == digest => Ok(()),
        Some(_) => Err("differs from the built-in pack"),
        None => Err("is not a built-in pack this build knows"),
    }
}

/// Every stored pack row: (id, rev) to digest.
pub(crate) fn stored_packs(c: &Connection) -> Result<BTreeMap<(String, u32), String>, StoreError> {
    let mut st = c.prepare("SELECT id, rev, digest FROM pack")?;
    let rows = st
        .query_map([], |r| Ok(((r.get(0)?, r.get(1)?), r.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

/// What a restore does with the backup's packs, computed the same way for the preview
/// and for the restore itself.
#[derive(Debug, Default)]
struct PackPlan {
    /// Packs not stored here.
    new: Vec<NewPack>,
    /// Stored learner packs a replace overwrites (same ID and revision, another digest).
    replaced: Vec<String>,
    /// Packs the built-in policy refuses, or built-in rows with another digest.
    refused: Vec<String>,
}

fn pack_plan(
    stored: &BTreeMap<(String, u32), String>,
    incoming: &[ExportPack],
    builtins: &Builtins,
) -> PackPlan {
    let mut plan = PackPlan::default();
    for p in incoming {
        let key = format!("{}@{}", p.id, p.rev);
        let allowed = pack_policy(builtins, &p.id, p.rev, &p.digest).is_ok();
        match stored.get(&(p.id.clone(), p.rev)) {
            Some(d) if *d == p.digest => {
                if !allowed {
                    plan.refused.push(key);
                }
            }
            Some(_) => {
                if allowed && !p.id.starts_with(RESERVED_PACK_PREFIX) {
                    plan.replaced.push(key);
                } else {
                    plan.refused.push(key);
                }
            }
            None => {
                if !allowed {
                    plan.refused.push(key);
                }
                plan.new.push(NewPack {
                    id: p.id.clone(),
                    rev: p.rev,
                    digest: p.digest.clone(),
                    title: Pack::parse(&p.body)
                        .map(|x| x.title().to_owned())
                        .unwrap_or_default(),
                    allowed,
                });
            }
        }
    }
    plan
}

/// The topics, then the folders, places, names and goals.
fn insert_threads(w: &Tx<'_>, data: &ExportData, f: &Filter) -> Result<(), StoreError> {
    let invalid = |_| bad("a record fails validation");
    for t in data.threads.iter().filter(|t| f.thread(&t.id)) {
        NewThread {
            id: t.id.clone(),
            subject: t.subject.clone(),
            title: t.title.clone(),
            kind: t.kind,
            topic: t.topic.clone(),
        }
        .validate_stored()
        .map_err(invalid)?;
        threads::insert_thread(w, t)?;
    }
    places::insert(w, data, |id| f.thread(id), f.places.as_ref())
}

/// The evidence of each review answer by its attempt, indexed once: a scan per answer is
/// quadratic on a long or a prepared file.
fn evidence_by_attempt(evidence: &[EvidenceRecord]) -> BTreeMap<&str, &AnswerEvidence> {
    let mut map = BTreeMap::new();
    for e in evidence.iter().filter(|e| e.run_id.is_none()) {
        if let Some(attempt) = e.attempt_id.as_deref() {
            map.entry(attempt).or_insert(&e.evidence);
        }
    }
    map
}

/// Inserts the selected records, validating each through the core and the schema. Only
/// packs referenced by the selected records are imported; with `builtins`, each of them
/// must pass [`pack_policy`].
fn insert_data(
    w: &Tx<'_>,
    data: &ExportData,
    f: &Filter,
    builtins: Option<&Builtins>,
) -> Result<(), StoreError> {
    let invalid = |_| bad("a record fails validation");
    let wanted = referenced_packs(data, f);
    for p in data
        .packs
        .iter()
        .filter(|p| wanted.contains(&(p.id.clone(), p.rev)))
    {
        let pack = Pack::parse(&p.body).map_err(|_| bad("a pack fails validation"))?;
        if pack.id().as_str() != p.id || pack.rev().0 != p.rev || pack.digest() != p.digest {
            return Err(bad("a pack does not match its identity or digest"));
        }
        if let Some(b) = builtins {
            pack_policy(b, &p.id, p.rev, &p.digest).map_err(|_| BUILTIN_CONFLICT)?;
        }
        learning::put_pack(w, &pack)?;
    }
    insert_threads(w, data, f)?;
    for s in data.sessions.iter().filter(|s| f.thread(&s.thread_id)) {
        restore_session::insert(w, s)?;
    }
    marks::insert(w, data, f.marks.as_ref())?;
    let answer_evidence = evidence_by_attempt(&data.evidence);
    for r in data.review_answers.iter().filter(|r| {
        f.review_answers
            .as_ref()
            .is_none_or(|s| s.contains(&r.client_event))
    }) {
        let attempt = study::review_attempt_id(&r.client_event);
        let evidence = answer_evidence.get(attempt.as_str()).copied();
        study::import_review_answer(w, r, evidence)?;
    }
    for a in f.kept(data) {
        insert_kept(w, a)?;
    }
    for r in data
        .reviews
        .iter()
        .filter(|r| f.reviews.as_ref().is_none_or(|s| s.contains(&r.skill)))
    {
        let memory: atlas_core::review::ReviewState = serde_json::from_value(r.memory.clone())
            .map_err(|_| bad("a review state fails validation"))?;
        if atlas_core::withdrawn::skill_parts(&r.skill).is_none() {
            return Err(bad("a review skill is not pack/task"));
        }
        study::write_review(w, &r.skill, &memory, &r.last_attempt)?;
    }
    let restored = data.sessions.iter().filter(|s| f.thread(&s.thread_id));
    crate::memory::mark_restored(w, data, restored)?;
    w.hit(FailPoint::RestoreHalfway)?;
    for s in data.thread_states.iter().filter(|s| f.thread(&s.thread_id)) {
        ThreadStateSave {
            thread_id: s.thread_id.clone(),
            seq: s.seq,
            note: s.note.clone(),
            draft: s.draft.clone(),
            scene: s.scene.clone(),
            view: s.view.clone(),
        }
        .validate()
        .map_err(invalid)?;
        threads::insert_state(w, s)?;
    }
    // Ordinals are 1, 2, 3, ... per thread, as the store numbers them; anything else would
    // break appending after the restore.
    let mut ordinals: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
    for m in data.messages.iter().filter(|m| f.thread(&m.thread_id)) {
        ordinals.entry(&m.thread_id).or_default().push(m.ordinal);
    }
    for v in ordinals.values_mut() {
        v.sort_unstable();
        let numbered = v.iter().zip(1u32..).all(|(o, n)| *o == n);
        if !numbered || v.len() > MAX_MESSAGES_PER_THREAD as usize {
            return Err(bad(
                "the messages of a thread are not numbered 1, 2, 3, ...",
            ));
        }
    }
    for m in data.messages.iter().filter(|m| f.thread(&m.thread_id)) {
        crate::model::id("message.id", &m.id).map_err(invalid)?;
        crate::model::text("message.body", &m.body, MAX_TEXT_BYTES).map_err(invalid)?;
        threads::insert_message(w, m)?;
    }
    for n in data
        .notes
        .iter()
        .filter(|n| f.notes.as_ref().is_none_or(|s| s.contains(&n.id)))
    {
        n.validate().map_err(invalid)?;
        threads::insert_note(w, n)?;
    }
    for r in &data.assessment_runs {
        let run: atlas_core::assessment::AssessmentRun = serde_json::from_value(r.snapshot.clone())
            .map_err(|_| bad("an assessment snapshot fails validation"))?;
        let keep = match &r.thread_id {
            Some(t) => f.thread(t),
            None => f
                .runs
                .as_ref()
                .is_none_or(|s| s.contains(run.id().as_str())),
        };
        if keep {
            learning::insert_run(
                w,
                &LoadedRun {
                    run,
                    thread_id: r.thread_id.clone(),
                    session_id: r.session_id.clone(),
                    pack: r.pack.clone(),
                    updated_utc: r.updated_utc,
                },
            )?;
        }
    }
    let mut seen = BTreeSet::new();
    for e in data
        .evidence
        .iter()
        .filter(|e| f.evidence.as_ref().is_none_or(|s| s.contains(&e.key())))
    {
        if !seen.insert(e.key()) {
            return Err(bad("an answer has evidence twice"));
        }
        study::insert_evidence_record(w, e)?;
    }
    if f.plan {
        // Read by reference: the plan is free JSON, and a copy of a prepared one is large.
        let book = atlas_core::plan::PlanBook::deserialize(&data.plan)
            .map_err(|_| bad("the plan fails validation"))?;
        for rev in data.plan["revisions"].as_array().into_iter().flatten() {
            let nodes: Vec<atlas_core::plan::PlanNode> = Vec::deserialize(&rev["content"]["nodes"])
                .map_err(|_| bad("the plan fails validation"))?;
            crate::model::plan_nodes(&nodes).map_err(invalid)?;
        }
        learning::write_plan(w, &book)?;
    }
    threads::write_preferences(w, &f.preferences).map_err(invalid)?;
    for (key, value) in data
        .ui_state
        .iter()
        .filter(|(k, _)| f.ui_state.as_ref().is_none_or(|s| s.contains(*k)))
    {
        // Restored values carry no time of their own.
        crate::ui_state::put_in(w, key, Some(value), UtcMillis(0)).map_err(invalid)?;
    }
    let broken: i64 = w.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |r| {
        r.get(0)
    })?;
    if broken != 0 {
        return Err(bad("a record refers to a missing record"));
    }
    Ok(())
}

/// Deletes every learner record (packs stay: they are content, not learner data).
fn clear(w: &Tx<'_>) -> Result<(), StoreError> {
    w.execute_batch(
        // Reference tables the export does not carry (`resume`, `source_record`,
        // evidence without an attempt) are kept; evidence of replaced attempts goes with them.
        "DELETE FROM answer_evidence; DELETE FROM message; DELETE FROM review;
         DELETE FROM review_answer; DELETE FROM submission; DELETE FROM review_miss;
         DELETE FROM diagnostic_evidence WHERE attempt_id IS NOT NULL;
         DELETE FROM thread_state; DELETE FROM assessment_run; DELETE FROM attempt; DELETE FROM session;
         DELETE FROM note; DELETE FROM thread; DELETE FROM plan_node; DELETE FROM plan;
         DELETE FROM setting; DELETE FROM skill_preference; DELETE FROM ui_state;
         DELETE FROM folder; DELETE FROM goal; DELETE FROM task_mark;",
    )?;
    Ok(())
}

/// Groups records by thread once (linear), keeping their order.
fn by_thread<'a, T>(
    items: &'a [T],
    key: impl Fn(&T) -> Option<&str>,
) -> BTreeMap<&'a str, Vec<&'a T>>
where
    T: 'a,
{
    let mut m: BTreeMap<&str, Vec<&T>> = BTreeMap::new();
    for x in items {
        if let Some(k) = key(x) {
            m.entry(k).or_default().push(x);
        }
    }
    m
}

/// Content digest per thread: the thread with its state, messages, sessions and runs.
fn thread_digests(d: &ExportData) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let states = by_thread(&d.thread_states, |s| Some(s.thread_id.as_str()));
    let messages = by_thread(&d.messages, |m| Some(m.thread_id.as_str()));
    let sessions = by_thread(&d.sessions, |s| Some(s.thread_id.as_str()));
    let runs = by_thread(&d.assessment_runs, |r| r.thread_id.as_deref());
    let places = by_thread(&d.places.threads, |t| Some(t.thread_id.as_str()));
    for t in &d.threads {
        let id = t.id.as_str();
        let owned = serde_json::json!({
            "thread": t,
            "state": states.get(id).and_then(|v| v.first()),
            "messages": messages.get(id).map(Vec::as_slice).unwrap_or_default(),
            "sessions": sessions.get(id).map(Vec::as_slice).unwrap_or_default(),
            "runs": runs.get(id).map(Vec::as_slice).unwrap_or_default(),
            "place": places.get(id).and_then(|v| v.first()),
        });
        out.insert(t.id.clone(), sha256_hex(owned.to_string().as_bytes()));
    }
    out
}

fn run_id(r: &ExportRun) -> String {
    r.snapshot
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// Records by their identifier (the first of a repeated one), so that comparing two long
/// histories takes one pass over each.
fn by_id<'a, T, K: Ord>(items: &'a [T], id: impl Fn(&'a T) -> K) -> BTreeMap<K, &'a T> {
    let mut map = BTreeMap::new();
    for item in items {
        map.entry(id(item)).or_insert(item);
    }
    map
}

/// The runs a merge leaves equal to the backup's: those it adds, and local ones that are the
/// same. Evidence on a run follows the run (a conflicting run keeps its local evidence only,
/// review 04core C3).
fn runs_after_merge(
    here: &ExportData,
    there: &ExportData,
    add_threads: &BTreeSet<String>,
    add_runs: &BTreeSet<String>,
) -> BTreeSet<String> {
    let local = by_id(&here.assessment_runs, run_id);
    let runs = there.assessment_runs.iter();
    runs.filter_map(|r| {
        let id = run_id(r);
        let added = match &r.thread_id {
            Some(t) => add_threads.contains(t),
            None => add_runs.contains(&id),
        };
        let same = local.get(&id) == Some(&r);
        (added || same).then_some(id)
    })
    .collect()
}

/// Compares the current data with the backup.
fn compare(here: &ExportData, there: &ExportData) -> (Conflicts, Filter) {
    let mut c = Conflicts::default();
    let push = |list: &mut Vec<String>, id: &str| {
        if list.len() < MAX_LISTED_CONFLICTS {
            list.push(id.to_owned());
        }
    };
    let mut total = 0u32;
    let (a, b) = (thread_digests(here), thread_digests(there));
    let mut add_threads = BTreeSet::new();
    for (id, d) in &b {
        match a.get(id) {
            None => {
                add_threads.insert(id.clone());
            }
            Some(x) if x != d => {
                total += 1;
                push(&mut c.threads, id);
            }
            Some(_) => {}
        }
    }
    let mut add_notes = BTreeSet::new();
    let notes_here = by_id(&here.notes, |n| n.id.as_str());
    for n in &there.notes {
        match notes_here.get(n.id.as_str()).copied() {
            None => {
                // A note on a thread that is not added and not here cannot be merged.
                if n.thread_id
                    .as_ref()
                    .is_none_or(|t| a.contains_key(t) || add_threads.contains(t))
                {
                    add_notes.insert(n.id.clone());
                }
            }
            Some(x) if x != n => {
                total += 1;
                push(&mut c.notes, &n.id);
            }
            Some(_) => {}
        }
    }
    let mut add_runs = BTreeSet::new();
    let runs_here = by_id(&here.assessment_runs, run_id);
    for r in there
        .assessment_runs
        .iter()
        .filter(|r| r.thread_id.is_none())
    {
        let id = run_id(r);
        match runs_here.get(&id).copied() {
            None => {
                add_runs.insert(id);
            }
            Some(x) if x != r => {
                total += 1;
                push(&mut c.runs, &id);
            }
            Some(_) => {}
        }
    }
    let (hp, tp) = (&here.preferences, &there.preferences);
    let mut merge_prefs = PreferencePatch::default();
    macro_rules! pref {
        ($field:ident, $name:literal) => {
            match (&hp.$field, &tp.$field) {
                (Some(x), Some(y)) if x != y => c.preferences.push($name),
                (None, Some(y)) => merge_prefs.$field = Some(y.clone()),
                _ => {}
            }
        };
    }
    pref!(theme, "theme");
    pref!(grid, "grid");
    pref!(mode, "mode");
    pref!(skills_off, "skills_off");
    pref!(plan_view, "plan_view");
    pref!(locale, "locale");
    total += c.preferences.len() as u32;
    let empty_plan = |v: &Value| {
        v.get("revisions")
            .and_then(Value::as_array)
            .is_none_or(Vec::is_empty)
    };
    let plan_here = !empty_plan(&here.plan);
    let plan_there = !empty_plan(&there.plan);
    c.plan = plan_here && plan_there && here.plan != there.plan;
    total += u32::from(c.plan);
    // A review answer under an event both hold with another record: the local one stays.
    let answers_here = by_id(&here.review_answers, |r| r.client_event.as_str());
    for r in &there.review_answers {
        if answers_here
            .get(r.client_event.as_str())
            .is_some_and(|x| *x != r)
        {
            total += 1;
            push(&mut c.review_answers, &r.client_event);
        }
    }
    // Evidence of one answer with other values on each side: the local one stays. An
    // answer or run that is a conflict already counts once.
    let reported: BTreeSet<String> = c
        .review_answers
        .iter()
        .map(|e| format!("attempt:{}", study::review_attempt_id(e)))
        .collect();
    let keyed_here = by_id(&here.evidence, EvidenceRecord::key);
    for e in &there.evidence {
        let key = e.key();
        let run_reported = e
            .run_id
            .as_ref()
            .is_some_and(|r| c.runs.iter().any(|x| x == r));
        if !reported.contains(&key)
            && !run_reported
            && keyed_here.get(&key).is_some_and(|x| *x != e)
        {
            total += 1;
            push(&mut c.evidence, &key);
        }
    }
    // Reviews follow their attempt: only for attempts that will exist after the merge.
    let attempts_after: BTreeSet<String> = here
        .sessions
        .iter()
        .chain(
            there
                .sessions
                .iter()
                .filter(|s| add_threads.contains(&s.thread_id)),
        )
        .flat_map(|s| {
            s.snapshot
                .get("attempts")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|a| a.get("id").and_then(Value::as_str).map(str::to_owned))
        })
        .collect();
    // Review answers are self-contained: one whose event is new here is added; one whose
    // event exists here keeps the local record (an event names one answer).
    let add_review_answers: BTreeSet<String> = there
        .review_answers
        .iter()
        .filter(|r| !answers_here.contains_key(r.client_event.as_str()))
        .map(|r| r.client_event.clone())
        .collect();
    let attempts_after: BTreeSet<String> = attempts_after
        .into_iter()
        .chain(
            here.review_answers
                .iter()
                .map(|r| &r.client_event)
                .chain(&add_review_answers)
                .map(|e| study::review_attempt_id(e)),
        )
        .chain(there.kept_attempts.iter().map(|a| a.id.clone()))
        .collect();
    // Evidence on a review answer follows the backup's answer: one the merge adds, or one
    // equal to the local record. A local answer under the same event with another answer
    // keeps its own evidence (or none), so calibration never pairs the backup's confidence
    // with the local result (review 04ui S1).
    let review_evidence_targets: BTreeSet<String> = there
        .review_answers
        .iter()
        .filter(|r| {
            add_review_answers.contains(&r.client_event)
                || answers_here.get(r.client_event.as_str()) == Some(r)
        })
        .map(|r| study::review_attempt_id(&r.client_event))
        .collect();
    let review_attempts_here: BTreeSet<String> = here
        .review_answers
        .iter()
        .map(|r| study::review_attempt_id(&r.client_event))
        .collect();
    let runs_after = runs_after_merge(here, there, &add_threads, &add_runs);
    let add_evidence = there
        .evidence
        .iter()
        .filter(|e| !keyed_here.contains_key(&e.key()))
        .filter(|e| match (&e.attempt_id, &e.run_id) {
            (Some(a), _) if review_attempts_here.contains(a) => review_evidence_targets.contains(a),
            (Some(a), _) => attempts_after.contains(a),
            (None, Some(r)) => runs_after.contains(r),
            _ => false,
        })
        .map(EvidenceRecord::key)
        .collect();
    let reviews_here = by_id(&here.reviews, |r| r.skill.as_str());
    let add_reviews = there
        .reviews
        .iter()
        .filter(|r| !reviews_here.contains_key(r.skill.as_str()))
        .filter(|r| attempts_after.contains(&r.last_attempt))
        .map(|r| r.skill.clone())
        .collect();
    let places = places::compare(&here.places, &there.places, &mut c, &mut total);
    c.total = total;
    (
        c,
        Filter {
            threads: Some(add_threads),
            notes: Some(add_notes),
            runs: Some(add_runs),
            reviews: Some(add_reviews),
            review_answers: Some(add_review_answers),
            evidence: Some(add_evidence),
            // A merge adds the screens' state only under keys this store does not have.
            ui_state: Some(new_keys(&here.ui_state, &there.ui_state)),
            places: Some(places),
            marks: Some(marks::missing(here, there)),
            plan: !plan_here && plan_there,
            preferences: merge_prefs,
        },
    )
}

/// The keys of `there` that `here` does not have.
fn new_keys(here: &BTreeMap<String, String>, there: &BTreeMap<String, String>) -> BTreeSet<String> {
    let new = there.keys().filter(|k| !here.contains_key(*k));
    new.cloned().collect()
}

impl Store {
    /// Everything the store holds, as an export file (pretty JSON).
    pub fn export_json(&mut self, now: UtcMillis) -> Result<String, StoreError> {
        #[cfg(debug_assertions)]
        let hook = self.export_hook.take();
        let data = self.read(|c| {
            collect_with(c, || {
                #[cfg(debug_assertions)]
                if let Some(mut h) = hook {
                    (h.0)();
                }
            })
        })?;
        let version = version_of(&data);
        let file = ExportFile {
            format: EXPORT_FORMAT.to_owned(),
            version,
            // An app refuses a backup of a schema above its own before it reads it.
            schema: match version {
                PLAIN_EXPORT_VERSION => PLAIN_SCHEMA,
                TYPED_EXPORT_VERSION => TYPED_SCHEMA,
                PLACES_EXPORT_VERSION => PLACES_SCHEMA,
                _ => SCHEMA_VERSION,
            },
            exported_utc: now.0,
            digest: data_digest(&data)?,
            data,
        };
        let text = serde_json::to_string_pretty(&file).map_err(|_| StoreError::WriteFailed)?;
        // Never write a backup that restore would refuse: the limit applies to the exact
        // bytes written, which is what `parse_export` and the host's bounded read check.
        match excess(&text) {
            Some(excess) => Err(excess.refusal()),
            None => Ok(text),
        }
    }

    /// A second, read-only connection to this store's file, so that an export need not keep
    /// the learner's store waiting: [`Store::export_json`] on it reads one consistent state
    /// while this store goes on writing. `None` for a store without a file.
    pub fn export_source(&mut self) -> Result<Option<Store>, StoreError> {
        let Some(dir) = &self.dir else {
            return Ok(None);
        };
        #[allow(unused_mut)]
        let mut source = Store::open_read_only(&dir.join(crate::DB_FILE))?;
        #[cfg(debug_assertions)]
        {
            source.export_hook = self.export_hook.take();
        }
        Ok(Some(source))
    }

    /// Parses and validates a backup in a staging store. Nothing here changes.
    pub fn stage_restore(text: &str, now: UtcMillis) -> Result<StagedRestore, StoreError> {
        let file = parse_export(text)?;
        Self::stage(file.data, file.digest, file.exported_utc, file.schema, now)
    }

    /// Like [`Store::stage_restore`] for a copy of the database (`backups/*.sqlite3`) that
    /// was written at `copied`. The file is only read: an earlier schema is brought to this
    /// build's in memory.
    pub fn stage_copy(
        file: &std::path::Path,
        copied: UtcMillis,
        now: UtcMillis,
    ) -> Result<StagedRestore, StoreError> {
        let (mut copy, schema) = crate::copies::in_memory(file, now)?;
        let data = copy.read(collect).map_err(crate::copies::not_a_copy)?;
        let digest = data_digest(&data)?;
        Self::stage(data, digest, copied.0, schema, now)
    }

    fn stage(
        data: ExportData,
        file_digest: String,
        exported_utc: i64,
        schema: u32,
        now: UtcMillis,
    ) -> Result<StagedRestore, StoreError> {
        let mut staging = Store::open_in_memory(now)?;
        staging.write(now, |w| insert_data(w, &data, &Filter::all(&data), None))?;
        let incoming = staging.status()?.inventory;
        // Normalize through the staging store, so comparisons see what a restore writes.
        let data = staging.read(collect)?;
        Ok(StagedRestore {
            data,
            file_digest,
            exported_utc,
            schema,
            incoming,
        })
    }

    /// Runs the debug-only hook between the checks outside the write transaction and the
    /// transaction itself (tests use it to commit from another connection right there).
    fn before_restore_write(&mut self) {
        #[cfg(debug_assertions)]
        if let Some(h) = self.restore_hook.as_mut() {
            (h.0)();
        }
    }

    /// The preview for the restore dialog: counts on both sides, what a merge adds, and
    /// the conflicting objects. Counts, comparison and token come from one read
    /// transaction, so the token always names the state the preview describes.
    pub fn restore_preview(
        &mut self,
        staged: &StagedRestore,
    ) -> Result<RestorePreview, StoreError> {
        let builtins = self.builtins.clone();
        let (current, (here, conflicts, filter, packs), token) = self.read(|c| {
            // Data here that does not read must not keep a good backup out: it compares as
            // none. A replace stays possible, a merge refuses (`restore` reads it again).
            let here = match collect(c) {
                Err(StoreError::Corrupt { .. }) => nothing(),
                read => read?,
            };
            Ok((
                inventory(c)?,
                compare_in(c, here, staged, &builtins)?,
                token_for(staged, data_rev(c)?),
            ))
        })?;
        // Count what a merge would add by running it on a copy.
        let mut probe = Store::open_in_memory(UtcMillis(0))?;
        probe.write(UtcMillis(0), |w| {
            insert_data(w, &here, &Filter::all(&here), None)
        })?;
        let before = probe.status()?.inventory;
        let merged = if conflicts.packs.is_empty() {
            probe.write(UtcMillis(0), |w| {
                insert_data(w, &staged.data, &filter, None)
            })?;
            probe.status()?.inventory
        } else {
            before.clone()
        };
        Ok(RestorePreview {
            token,
            exported_utc: staged.exported_utc,
            schema: staged.schema,
            current,
            incoming: staged.incoming.clone(),
            merge_adds: diff(&merged, &before),
            conflicts,
            new_packs: packs.new,
            replaced_packs: packs.replaced,
        })
    }

    /// Applies the learner's choice. The token must come from a preview of the current
    /// state: if anything was written since, the restore is refused as a conflict. The
    /// token, the comparison and the pack plan are checked again inside the immediate
    /// write transaction, so a write by another process after the preview (or after the
    /// safety copy) is never overwritten.
    pub fn restore(
        &mut self,
        staged: &StagedRestore,
        mode: RestoreMode,
        token: &str,
        now: UtcMillis,
    ) -> Result<RestoreReceipt, StoreError> {
        // Early refusal, before a safety copy is written for nothing.
        self.read(|c| check_token(c, staged, token))?;
        let builtins = self.builtins.clone();
        let shipped = self.builtin_packs.clone();
        match mode {
            RestoreMode::Keep => Ok(RestoreReceipt {
                mode,
                changed: false,
                safety_copy: None,
                inventory: self.status()?.inventory,
            }),
            RestoreMode::Merge => {
                self.before_restore_write();
                let mut changed = false;
                self.write(now, |w| {
                    check_token(w, staged, token)?;
                    let (_, conflicts, filter, _) = compare_in(w, collect(w)?, staged, &builtins)?;
                    if !conflicts.packs.is_empty() {
                        return Err(StoreError::Conflict {
                            detail: "a pack in the backup differs from the stored one; choose keep or replace",
                        });
                    }
                    if filter.adds_nothing() {
                        // Already merged: nothing is written, `data_rev` and other previews stay.
                        w.unchanged();
                        return Ok(());
                    }
                    insert_data(w, &staged.data, &filter, Some(&builtins))?;
                    reassert_builtins(w, &shipped)?;
                    crate::sync::journal::merged(w, now)?;
                    changed = true;
                    Ok(())
                })?;
                Ok(RestoreReceipt {
                    mode,
                    changed,
                    safety_copy: None,
                    inventory: self.status()?.inventory,
                })
            }
            RestoreMode::Replace => {
                let data = &staged.data;
                let refused = self.read(|c| {
                    Ok(!pack_plan(&stored_packs(c)?, &data.packs, &builtins)
                        .refused
                        .is_empty())
                })?;
                if refused {
                    return Err(BUILTIN_CONFLICT);
                }
                // A copy taken before the transaction; if the token turns out stale inside
                // it, the copy is merely redundant.
                let safety_copy = self.safety_copy("before-restore", now)?;
                self.before_restore_write();
                self.write(now, |w| {
                    check_token(w, staged, token)?;
                    let plan = pack_plan(&stored_packs(w)?, &data.packs, &builtins);
                    if !plan.refused.is_empty() {
                        return Err(BUILTIN_CONFLICT);
                    }
                    let kept = device::Kept::take(w)?;
                    clear(w)?;
                    // Exactly the learner packs the preview listed as replaced.
                    for p in data
                        .packs
                        .iter()
                        .filter(|p| plan.replaced.contains(&format!("{}@{}", p.id, p.rev)))
                    {
                        w.execute(
                            "DELETE FROM pack WHERE id=?1 AND rev=?2",
                            params![p.id, p.rev],
                        )?;
                    }
                    insert_data(w, data, &Filter::all(data), Some(&builtins))?;
                    kept.put_back(w, data.preferences.locale)?;
                    reassert_builtins(w, &shipped)?;
                    crate::sync::journal::replaced(w)
                })?;
                Ok(RestoreReceipt {
                    mode,
                    changed: true,
                    safety_copy,
                    inventory: self.status()?.inventory,
                })
            }
        }
    }
}

/// The change counter, read in the caller's transaction.
fn data_rev(c: &Connection) -> Result<i64, StoreError> {
    Ok(c.query_row(
        "SELECT value FROM store_meta WHERE key='data_rev'",
        [],
        |r| r.get(0),
    )?)
}

/// The preview token: the backup and the change counter it was compared with.
fn token_for(staged: &StagedRestore, rev: i64) -> String {
    sha256_hex(format!("{}\n{rev}", staged.file_digest).as_bytes())
}

fn check_token(c: &Connection, staged: &StagedRestore, token: &str) -> Result<(), StoreError> {
    if token_for(staged, data_rev(c)?) != token {
        return Err(StoreError::Conflict {
            detail: "the data changed since the preview; preview again",
        });
    }
    Ok(())
}

/// The data of a store that holds nothing.
fn nothing() -> ExportData {
    ExportData {
        plan: serde_json::json!({"revisions": [], "active": null}),
        ..Default::default()
    }
}

/// Conflicts, the merge filter and the pack plan of a staged backup against the store,
/// in the caller's transaction. Pack conflicts are every refused or replaced pack,
/// checked against every stored pack row (not only the packs current records use).
fn compare_in(
    c: &Connection,
    here: ExportData,
    staged: &StagedRestore,
    builtins: &Builtins,
) -> Result<(ExportData, Conflicts, Filter, PackPlan), StoreError> {
    let stored = stored_packs(c)?;
    let (mut conflicts, mut filter) = compare(&here, &staged.data);
    // The language of this computer is not in `here`, and a merge does not change it.
    if device::language(c)?.is_some() && filter.preferences.locale.take().is_some() {
        conflicts.total += 1;
        conflicts.preferences.push("locale");
    }
    let plan = pack_plan(&stored, &staged.data.packs, builtins);
    for key in plan.refused.iter().chain(&plan.replaced) {
        conflicts.total += 1;
        if conflicts.packs.len() < MAX_LISTED_CONFLICTS {
            conflicts.packs.push(key.clone());
        }
    }
    Ok((here, conflicts, filter, plan))
}

fn diff(after: &Inventory, before: &Inventory) -> Inventory {
    let d = |a: u32, b: u32| a.saturating_sub(b);
    Inventory {
        threads: d(after.threads, before.threads),
        thread_states: d(after.thread_states, before.thread_states),
        messages: d(after.messages, before.messages),
        notes: d(after.notes, before.notes),
        sessions: d(after.sessions, before.sessions),
        attempts: d(after.attempts, before.attempts),
        assessment_runs: d(after.assessment_runs, before.assessment_runs),
        open_runs: d(after.open_runs, before.open_runs),
        plan_revisions: d(after.plan_revisions, before.plan_revisions),
        preferences: d(after.preferences, before.preferences),
        folders: d(after.folders, before.folders),
        goals: d(after.goals, before.goals),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_newer_version_is_reported_before_the_structure_is_checked() {
        let text = r#"{"format":"atlas-export","version":8,"anything":"else"}"#;
        assert_eq!(
            parse_export(text).unwrap_err(),
            StoreError::NewerBackup {
                found: 8,
                supported: EXPORT_VERSION
            }
        );
    }

    #[test]
    fn the_browser_preferences_backup_is_not_mistaken_for_an_export() {
        let text = r#"{"format":"atlas-backup","version":1,"items":{"theme":"dark"}}"#;
        assert_eq!(
            parse_export(text).unwrap_err(),
            StoreError::NotBackup {
                detail: "the file is not a Crastum export"
            }
        );
    }

    #[test]
    fn oversized_input_is_refused_before_parsing() {
        let text = " ".repeat(MAX_EXPORT_BYTES + 1);
        assert_eq!(parse_export(&text).unwrap_err().code(), "not_backup");
    }
}
