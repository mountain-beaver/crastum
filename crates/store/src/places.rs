//! Folders, the places of topics and what the naming model said about a topic (D-118,
//! D-121). The rules (which word on a place is the strongest, the limits) are the core's
//! (`atlas_core::places`); this module keeps the rows.

use std::collections::BTreeMap;

use atlas_core::model::UtcMillis;
use atlas_core::places::{
    LocalDate, Place, PlaceError, PlaceFacts, Subject, check_folder, check_words, place_of,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::model::{self, MAX_TITLE_CHARS, MessageKind, MessageStatus, ThreadKind, ThreadMode};
use crate::sync::places::claim;
use crate::threads::{self, require_thread};
use crate::{Store, StoreError};

/// Most folders the learner can make on one device.
pub const MAX_FOLDERS: usize = 500;
/// Most characters of a title made from the first question, as the page makes it.
const QUESTION_TITLE_CHARS: usize = 72;

pub(crate) fn corrupt(detail: &'static str) -> StoreError {
    StoreError::Corrupt { detail }
}

impl From<PlaceError> for StoreError {
    fn from(e: PlaceError) -> StoreError {
        StoreError::Invalid {
            field: e.field,
            reason: e.reason,
        }
    }
}

/// A folder of topics, as listed and as exported.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Folder {
    /// Identifier.
    pub id: String,
    /// Name.
    pub name: String,
    /// Subject.
    pub subject: Subject,
    /// Day of the test, `YYYY-MM-DD` in the learner's calendar.
    pub test_date: Option<String>,
    /// Creation time, UTC milliseconds.
    pub created_utc: i64,
}

/// What the learner saves of a folder; without `id` a new one.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FolderSave {
    /// The folder to change.
    #[serde(default)]
    pub id: Option<String>,
    /// Name.
    pub name: String,
    /// Subject. Another one moves the topics of the folder with it.
    pub subject: Subject,
    /// Day of the test.
    pub test_date: Option<String>,
}

/// Where the learner puts a topic.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThreadPlace {
    /// The topic.
    pub thread_id: String,
    /// Its subject, unless a folder decides it.
    pub subject: Subject,
    /// Its folder; none takes it out.
    pub folder_id: Option<String>,
}

/// A topic as the page lists it: the summary with its place. `subject` is the place's, not
/// the label the topic was created with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ThreadRow {
    /// Identifier.
    pub id: String,
    /// Subject; `None` until someone chose one.
    pub subject: Option<Subject>,
    /// Folder.
    pub folder_id: Option<String>,
    /// The learner chose the place. A ready lesson has a subject without it, and is listed
    /// among the learner's topics only with it.
    pub placed: bool,
    /// Words the topic may be looked for by.
    pub search_words: Option<Vec<String>>,
    /// Title.
    pub title: String,
    /// Lesson or own topic.
    pub kind: ThreadKind,
    /// Built-in topic of a lesson.
    pub topic: Option<String>,
    /// Creation time, UTC milliseconds.
    pub created_utc: i64,
    /// Last activity, UTC milliseconds.
    pub updated_utc: i64,
    /// Hidden from the default list.
    pub archived: bool,
    /// Comes first.
    pub pinned: bool,
    /// Mode of the free chat.
    pub chat_mode: ThreadMode,
}

// ---------------------------------------------------------------- rows

/// A subject as stored. One of a later build reads as `other`.
pub(crate) fn subject_of(s: &str) -> Subject {
    Subject::parse(s).unwrap_or(Subject::Other)
}

/// The columns of a topic this module owns.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Columns {
    pub(crate) chosen: Option<(Subject, Option<String>)>,
    pub(crate) label: Option<(Subject, Vec<String>)>,
}

fn columns_from(
    place: Option<String>,
    folder: Option<String>,
    label: Option<String>,
    words: Option<String>,
) -> Result<Columns, StoreError> {
    let words = words
        .map(|w| serde_json::from_str(&w).map_err(|_| corrupt("search words do not parse")))
        .transpose()?;
    Ok(Columns {
        chosen: place.map(|s| (subject_of(&s), folder)),
        label: label.map(|s| (subject_of(&s), words.unwrap_or_default())),
    })
}

pub(crate) fn columns(c: &Connection, thread: &str) -> Result<Columns, StoreError> {
    let row = c
        .query_row(
            "SELECT place_subject, folder_id, label_subject, search_words FROM thread WHERE id=?1",
            [thread],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let Some((place, folder, label, words)) = row else {
        return Ok(Columns::default());
    };
    columns_from(place, folder, label, words)
}

pub(crate) fn write_columns(c: &Connection, thread: &str, to: &Columns) -> Result<(), StoreError> {
    if columns(c, thread)? == *to {
        return Ok(());
    }
    let words = to
        .label
        .as_ref()
        .map(|(_, w)| serde_json::to_string(w).map_err(|_| StoreError::WriteFailed))
        .transpose()?;
    c.execute(
        "UPDATE thread SET place_subject=?2, folder_id=?3, label_subject=?4, search_words=?5 WHERE id=?1",
        params![
            thread,
            to.chosen.as_ref().map(|(s, _)| s.as_str()),
            to.chosen.as_ref().and_then(|(_, f)| f.as_deref()),
            to.label.as_ref().map(|(s, _)| s.as_str()),
            words
        ],
    )?;
    Ok(())
}

/// A folder row with whether it is still there.
pub(crate) fn folder_row(c: &Connection, id: &str) -> Result<Option<(Folder, bool)>, StoreError> {
    Ok(folders_where(c, "id=?1", Some(id))?.pop())
}

fn folders_where(
    c: &Connection,
    filter: &str,
    id: Option<&str>,
) -> Result<Vec<(Folder, bool)>, StoreError> {
    let mut st = c.prepare(&format!(
        "SELECT id, name, subject, test_date, created_utc, deleted FROM folder
         WHERE {filter} ORDER BY created_utc, id"
    ))?;
    let row = |r: &rusqlite::Row<'_>| {
        Ok((
            Folder {
                id: r.get(0)?,
                name: r.get(1)?,
                subject: subject_of(&r.get::<_, String>(2)?),
                test_date: r.get(3)?,
                created_utc: r.get(4)?,
            },
            r.get::<_, i64>(5)? == 0,
        ))
    };
    let rows = match id {
        Some(id) => st.query_map([id], row)?.collect::<rusqlite::Result<_>>()?,
        None => st.query_map([], row)?.collect::<rusqlite::Result<_>>()?,
    };
    Ok(rows)
}

/// The folders the learner has.
pub(crate) fn folders(c: &Connection) -> Result<Vec<Folder>, StoreError> {
    let rows = folders_where(c, "deleted=0", None)?;
    Ok(rows.into_iter().map(|(f, _)| f).collect())
}

pub(crate) fn write_folder(c: &Connection, f: &Folder, there: bool) -> Result<(), StoreError> {
    c.execute(
        "INSERT INTO folder(id, name, subject, test_date, created_utc, deleted) VALUES(?1,?2,?3,?4,?5,?6)
         ON CONFLICT(id) DO UPDATE SET name=excluded.name, subject=excluded.subject,
           test_date=excluded.test_date, created_utc=excluded.created_utc, deleted=excluded.deleted",
        params![
            f.id,
            f.name,
            f.subject.as_str(),
            f.test_date,
            f.created_utc,
            i64::from(!there)
        ],
    )?;
    Ok(())
}

/// The folder, when the learner has it.
pub(crate) fn require_folder(c: &Connection, id: &str) -> Result<Folder, StoreError> {
    match folder_row(c, id)? {
        Some((f, true)) => Ok(f),
        _ => Err(StoreError::NotFound { what: "folder" }),
    }
}

/// A new identifier: `<prefix>-` and 32 random hex digits.
pub(crate) fn new_id(c: &Connection, prefix: &str) -> Result<String, StoreError> {
    let hex: String = c.query_row("SELECT lower(hex(randomblob(16)))", [], |r| r.get(0))?;
    Ok(format!("{prefix}-{hex}"))
}

// ---------------------------------------------------------------- places

/// Every folder, deleted ones too, to read the places of topics and goals by.
pub(crate) struct Places {
    folders: BTreeMap<String, (Folder, bool)>,
}

impl Places {
    pub(crate) fn load(c: &Connection) -> Result<Places, StoreError> {
        let rows = folders_where(c, "1", None)?;
        Ok(Places {
            folders: rows.into_iter().map(|r| (r.0.id.clone(), r)).collect(),
        })
    }

    /// The place given by a choice, a label and a built-in topic.
    pub(crate) fn of(
        &self,
        chosen: Option<(Subject, Option<&str>)>,
        label: Option<Subject>,
        topic: Option<&str>,
    ) -> Place {
        let folder = chosen
            .and_then(|(_, f)| f)
            .and_then(|id| self.folders.get(id));
        place_of(&PlaceFacts {
            chosen,
            folder: folder.map(|(f, there)| (f.subject, *there)),
            label,
            topic,
        })
    }

    fn of_columns(&self, k: &Columns, topic: Option<&str>) -> Place {
        let chosen = k.chosen.as_ref().map(|(s, f)| (*s, f.as_deref()));
        self.of(chosen, k.label.as_ref().map(|(s, _)| *s), topic)
    }

    /// The test dates of the folders. One that cannot be read (of a later build) says
    /// nothing.
    pub(crate) fn tests(&self) -> BTreeMap<String, LocalDate> {
        let date = |(f, there): &(Folder, bool)| {
            let text = f.test_date.as_deref().filter(|_| *there)?;
            Some((f.id.clone(), LocalDate::parse(text)?))
        };
        self.folders.values().filter_map(date).collect()
    }

    /// The place of every topic.
    pub(crate) fn threads(
        &self,
        c: &Connection,
    ) -> Result<BTreeMap<String, (Place, Columns)>, StoreError> {
        let mut st = c.prepare(
            "SELECT id, topic, place_subject, folder_id, label_subject, search_words FROM thread",
        )?;
        let rows = st
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        rows.into_iter()
            .map(|(id, topic, place, folder, label, words)| {
                let k = columns_from(place, folder, label, words)?;
                Ok((id, (self.of_columns(&k, topic.as_deref()), k)))
            })
            .collect()
    }
}

/// The topic with its place.
pub(crate) fn thread_row(c: &Connection, id: &str) -> Result<ThreadRow, StoreError> {
    let t = require_thread(c, id)?;
    let k = columns(c, id)?;
    let place = Places::load(c)?.of_columns(&k, t.topic.as_deref());
    Ok(row_of(t, place, k))
}

fn row_of(t: model::ThreadSummary, place: Place, k: Columns) -> ThreadRow {
    ThreadRow {
        id: t.id,
        subject: place.subject,
        folder_id: place.folder_id,
        placed: k.chosen.is_some(),
        search_words: k.label.map(|(_, w)| w).filter(|w| !w.is_empty()),
        title: t.title,
        kind: t.kind,
        topic: t.topic,
        created_utc: t.created_utc,
        updated_utc: t.updated_utc,
        archived: t.archived,
        pinned: t.pinned,
        chat_mode: t.chat_mode,
    }
}

// ---------------------------------------------------------------- names

/// The title the page gives an own topic from its first question (`titleFrom` in
/// `ui/src/lib/demo/learner.ts`; both sides test the same examples). A topic whose title is
/// another one was named by the learner. Should the two ever differ, topics keep their
/// titles.
pub(crate) fn title_from(question: &str) -> String {
    let gap = |c: char| c.is_whitespace() || c.is_control() || c == '\u{feff}';
    let words: Vec<&str> = question.split(gap).filter(|w| !w.is_empty()).collect();
    let words = words.join(" ");
    let chars: Vec<char> = words.chars().collect();
    if chars.len() <= QUESTION_TITLE_CHARS {
        return words;
    }
    let head: String = chars[..QUESTION_TITLE_CHARS - 1].iter().collect();
    let cut = match head.rfind(' ') {
        // The next character says whether the cut fell between two words. Positions are
        // compared in UTF-16 units, as the page counts them.
        Some(at)
            if chars[QUESTION_TITLE_CHARS - 1] != ' '
                && head[..at].encode_utf16().count() >= QUESTION_TITLE_CHARS / 2 =>
        {
            &head[..at]
        }
        _ => &head,
    };
    let loose = |c: char| gap(c) || ".,;:!?\u{2013}-".contains(c);
    format!("{}\u{2026}", cut.trim_end_matches(loose))
}

/// Whether the topic still has the title made from its first question.
fn has_first_title(c: &Connection, t: &model::ThreadSummary) -> Result<bool, StoreError> {
    let first: Option<String> = c
        .query_row(
            "SELECT body FROM message WHERE thread_id=?1 AND kind=?2 ORDER BY ordinal LIMIT 1",
            [&t.id, MessageKind::Learner.as_str()],
            |r| r.get(0),
        )
        .optional()?;
    Ok(first.is_some_and(|q| title_from(&q) == t.title))
}

/// What naming a topic starts from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelSource {
    /// The first question.
    pub question: String,
    /// The first complete reply to it.
    pub reply: String,
}

/// Why a topic is not named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelSkip {
    /// It is a built-in lesson.
    BuiltIn,
    /// It was named before.
    Labelled,
    /// It has no complete reply yet.
    NoReply,
}

/// The name of a topic as the model gave it, checked by the caller's validator and again
/// here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    /// Title.
    pub title: String,
    /// Subject.
    pub subject: Subject,
    /// Search words.
    pub words: Vec<String>,
}

fn label_skip(c: &Connection, t: &model::ThreadSummary) -> Result<Option<LabelSkip>, StoreError> {
    if t.kind != ThreadKind::Own {
        return Ok(Some(LabelSkip::BuiltIn));
    }
    let named =
        columns(c, &t.id)?.label.is_some() || crate::sync::places::named_unreadably(c, &t.id)?;
    Ok(named.then_some(LabelSkip::Labelled))
}

impl Store {
    /// The learner's folders, oldest first.
    pub fn folder_list(&mut self) -> Result<Vec<Folder>, StoreError> {
        self.read(folders)
    }

    /// Makes a folder, or changes the one named by `id`. The same values again write
    /// nothing.
    pub fn folder_save(&mut self, r: &FolderSave, now: UtcMillis) -> Result<Folder, StoreError> {
        check_folder(&r.name, r.test_date.as_deref())?;
        if let Some(id) = &r.id {
            model::id("folder.id", id)?;
        }
        self.write(now, |w| {
            let before =
                r.id.as_deref()
                    .map(|id| require_folder(w, id))
                    .transpose()?;
            let (id, created_utc) = match &before {
                Some(f) => (f.id.clone(), f.created_utc),
                None => {
                    if folders(w)?.len() >= MAX_FOLDERS {
                        return Err(StoreError::Invalid {
                            field: "folder",
                            reason: "there are 500 folders already",
                        });
                    }
                    (new_id(w, "f")?, now.0)
                }
            };
            let f = Folder {
                id,
                name: r.name.clone(),
                subject: r.subject,
                test_date: r.test_date.clone(),
                created_utc,
            };
            if before.as_ref() == Some(&f) {
                w.unchanged();
                return Ok(f);
            }
            if before.is_some_and(|b| b.name != f.name) {
                claim(w, ("folder", &f.id, "name"), json!(f.name), now)?;
            }
            write_folder(w, &f, true)?;
            Ok(f)
        })
    }

    /// Deletes a folder. Its topics and goals stay, with the subject they had in it.
    pub fn folder_delete(&mut self, id: &str, now: UtcMillis) -> Result<(), StoreError> {
        model::id("folder.id", id)?;
        self.write(now, |w| {
            let f = Folder {
                name: String::new(),
                test_date: None,
                ..require_folder(w, id)?
            };
            write_folder(w, &f, false)
        })
    }

    /// Puts a topic or a ready lesson into a folder or under a subject. This is not activity
    /// in it, and a lesson keeps its name and its answers.
    pub fn thread_place(&mut self, r: &ThreadPlace, now: UtcMillis) -> Result<(), StoreError> {
        model::id("thread_id", &r.thread_id)?;
        if let Some(f) = &r.folder_id {
            model::id("folder_id", f)?;
        }
        self.write(now, |w| {
            require_thread(w, &r.thread_id)?;
            let subject = match &r.folder_id {
                Some(f) => require_folder(w, f)?.subject,
                None => r.subject,
            };
            let mut k = columns(w, &r.thread_id)?;
            let same = |(s, f): &(Subject, Option<String>)| {
                // In a folder the subject kept beside it only stands in for the folder's.
                *f == r.folder_id && (f.is_some() || *s == subject)
            };
            if k.chosen.as_ref().is_some_and(same) {
                w.unchanged();
                return Ok(());
            }
            k.chosen = Some((subject, r.folder_id.clone()));
            write_columns(w, &r.thread_id, &k)
        })
    }

    /// [`Store::thread_list`] with the places of the topics.
    pub fn thread_rows(&mut self, include_archived: bool) -> Result<Vec<ThreadRow>, StoreError> {
        self.read(|c| {
            let mut places = Places::load(c)?.threads(c)?;
            let rows = threads::threads_all(c, include_archived)?.into_iter();
            Ok(rows
                .map(|t| {
                    let (place, k) = places.remove(&t.id).unwrap_or_default();
                    row_of(t, place, k)
                })
                .collect())
        })
    }

    /// One topic with its place.
    pub fn thread_row(&mut self, id: &str) -> Result<ThreadRow, StoreError> {
        model::id("thread_id", id)?;
        self.read(|c| thread_row(c, id))
    }

    /// What naming a topic starts from, or why it is not named.
    pub fn label_source(
        &mut self,
        thread: &str,
    ) -> Result<Result<LabelSource, LabelSkip>, StoreError> {
        model::id("thread_id", thread)?;
        self.read(|c| {
            let t = require_thread(c, thread)?;
            if let Some(skip) = label_skip(c, &t)? {
                return Ok(Err(skip));
            }
            let mut question = None;
            for m in threads::messages_of(c, thread)? {
                match (m.kind, m.status, question.take()) {
                    (MessageKind::Learner, _, None) => question = Some(m.body),
                    (MessageKind::Tutor, MessageStatus::Complete, Some(q)) => {
                        return Ok(Ok(LabelSource {
                            question: q,
                            reply: m.body,
                        }));
                    }
                    (_, _, q) => question = q,
                }
            }
            Ok(Err(LabelSkip::NoReply))
        })
    }

    /// Stores what the model called a topic, once. The title replaces only the one made
    /// from the first question, also when the learner renamed the topic while the model was
    /// answering, and the subject is used only until the learner chooses a place. Returns
    /// the topic as it is afterwards.
    pub fn label_store(
        &mut self,
        thread: &str,
        label: &Label,
        now: UtcMillis,
    ) -> Result<Result<ThreadRow, LabelSkip>, StoreError> {
        model::id("thread_id", thread)?;
        model::label("title", &label.title, MAX_TITLE_CHARS)?;
        check_words(&label.words)?;
        self.write(now, |w| {
            let t = require_thread(w, thread)?;
            if let Some(skip) = label_skip(w, &t)? {
                w.unchanged();
                return Ok(Err(skip));
            }
            if has_first_title(w, &t)? && t.title != label.title {
                crate::sync::places::title_from_label(w, &t, &label.title)?;
                w.execute(
                    "UPDATE thread SET title=?2 WHERE id=?1",
                    [thread, &label.title],
                )?;
            }
            let mut k = columns(w, thread)?;
            k.label = Some((label.subject, label.words.clone()));
            write_columns(w, thread, &k)?;
            thread_row(w, thread).map(Ok)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The examples of `ui/src/lib/demo/learner.test.ts`.
    #[test]
    fn a_title_is_made_as_the_page_makes_it() {
        let t = title_from;
        assert_eq!(t("  Motion   pictures "), "Motion pictures");
        assert_eq!(t(" why  is the sky blue? "), "why is the sky blue?");
        assert_eq!(
            t(
                "explain how TCP congestion control works, and why it needs slow start at all in practice"
            ),
            "explain how TCP congestion control works, and why it needs slow start\u{2026}"
        );
        assert_eq!(t(&"\u{1f600}".repeat(130)).chars().count(), 72);
        assert_eq!(t(&"x".repeat(72)), "x".repeat(72));
        assert_eq!(t(&"x".repeat(73)).chars().count(), 72);
        assert_eq!(t("a\u{0}\u{feff}\tb"), "a b");
        assert_eq!(t(""), "");
        // One space early in a long word: cut where the limit is.
        let long = format!("see {}", "y".repeat(100));
        assert_eq!(t(&long), format!("see {}\u{2026}", "y".repeat(67)));
    }
}
