//! Folders, places, names and goals in a backup (`places`, version 6). They are written as
//! they read here: a folder or topic that is gone is none, and a deleted folder is left out
//! after its topics took its subject.

use std::collections::BTreeSet;

use atlas_core::places::{Subject, check_folder, check_words};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::{Conflicts, ExportData, MAX_LISTED_CONFLICTS, bad};
use crate::goals::{check_row, goals_all, resolved, write_goal};
use crate::places::{Columns, Folder, Places, folders, write_columns, write_folder};
use crate::{StoreError, model};
use atlas_core::board::GoalRow;

/// The learner's choice of a place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportPlace {
    /// Subject.
    pub subject: Subject,
    /// Folder.
    pub folder_id: Option<String>,
}

/// What the naming model said.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportLabel {
    /// Subject.
    pub subject: Subject,
    /// Search words.
    pub words: Vec<String>,
}

/// The place and the name of one topic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThreadPlaces {
    /// The topic.
    pub thread_id: String,
    /// The learner's choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<ExportPlace>,
    /// What the model said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<ExportLabel>,
}

/// The `places` of a backup.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExportPlaces {
    /// Folders.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub folders: Vec<Folder>,
    /// Topics that have a place or a name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub threads: Vec<ThreadPlaces>,
    /// Goals.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub goals: Vec<GoalRow>,
}

impl ExportPlaces {
    pub(super) fn is_empty(&self) -> bool {
        self.folders.is_empty() && self.threads.is_empty() && self.goals.is_empty()
    }
}

/// The folders and goals of a backup that are not here.
#[derive(Debug, Default)]
pub(super) struct Missing {
    folders: BTreeSet<String>,
    goals: BTreeSet<String>,
}

impl Missing {
    pub(super) fn is_empty(&self) -> bool {
        self.folders.is_empty() && self.goals.is_empty()
    }
}

pub(super) fn collect(c: &Connection) -> Result<ExportPlaces, StoreError> {
    let places = Places::load(c)?;
    let threads = places
        .threads(c)?
        .into_iter()
        .filter(|(_, (_, k))| *k != Columns::default())
        .map(|(thread_id, (shown, k))| ThreadPlaces {
            thread_id,
            place: k.chosen.is_some().then(|| ExportPlace {
                subject: shown.subject.unwrap_or(Subject::Other),
                folder_id: shown.folder_id,
            }),
            label: k
                .label
                .map(|(subject, words)| ExportLabel { subject, words }),
        })
        .collect();
    let goals = goals_all(c)?.into_iter();
    Ok(ExportPlaces {
        folders: folders(c)?,
        threads,
        goals: goals
            .map(|g| resolved(c, &places, g))
            .collect::<Result<_, _>>()?,
    })
}

/// Writes the places of the selected topics, and the folders and goals in `only`.
pub(super) fn insert(
    w: &Connection,
    data: &ExportData,
    selected: impl Fn(&str) -> bool,
    only: Option<&Missing>,
) -> Result<(), StoreError> {
    let invalid = || bad("a folder, a place or a goal fails validation");
    let p = &data.places;
    let mut seen = BTreeSet::new();
    for f in &p.folders {
        if !seen.insert(&f.id)
            || model::id("folder.id", &f.id).is_err()
            || check_folder(&f.name, f.test_date.as_deref()).is_err()
        {
            return Err(invalid());
        }
        if only.is_none_or(|m| m.folders.contains(&f.id)) {
            write_folder(w, f, true)?;
        }
    }
    let topics: BTreeSet<&str> = data.threads.iter().map(|t| t.id.as_str()).collect();
    let mut seen = BTreeSet::new();
    for t in &p.threads {
        let folder = t.place.as_ref().and_then(|x| x.folder_id.as_deref());
        if !topics.contains(t.thread_id.as_str())
            || !seen.insert(&t.thread_id)
            || folder.is_some_and(|f| model::id("folder_id", f).is_err())
            || t.label
                .as_ref()
                .is_some_and(|l| check_words(&l.words).is_err())
        {
            return Err(invalid());
        }
        if selected(&t.thread_id) {
            let k = Columns {
                chosen: t.place.clone().map(|x| (x.subject, x.folder_id)),
                label: t.label.clone().map(|l| (l.subject, l.words)),
            };
            write_columns(w, &t.thread_id, &k)?;
        }
    }
    let mut seen = BTreeSet::new();
    for g in &p.goals {
        if !seen.insert(&g.id) || check_row(g).is_err() {
            return Err(invalid());
        }
        if only.is_none_or(|m| m.goals.contains(&g.id)) {
            write_goal(w, g)?;
        }
    }
    Ok(())
}

/// What a merge adds; a folder or goal both sides hold with other values is a conflict and
/// the one here stays.
pub(super) fn compare(
    here: &ExportPlaces,
    there: &ExportPlaces,
    c: &mut Conflicts,
    total: &mut u32,
) -> Missing {
    let mut out = Missing::default();
    let mut conflict = |list: &mut Vec<String>, id: &str| {
        *total += 1;
        if list.len() < MAX_LISTED_CONFLICTS {
            list.push(id.to_owned());
        }
    };
    for f in &there.folders {
        match here.folders.iter().find(|x| x.id == f.id) {
            None => {
                out.folders.insert(f.id.clone());
            }
            Some(x) if x != f => conflict(&mut c.folders, &f.id),
            Some(_) => {}
        }
    }
    for g in &there.goals {
        match here.goals.iter().find(|x| x.id == g.id) {
            None => {
                out.goals.insert(g.id.clone());
            }
            Some(x) if x != g => conflict(&mut c.goals, &g.id),
            Some(_) => {}
        }
    }
    out
}
