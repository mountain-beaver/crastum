//! Where a topic lives (D-118): its subject, its folder and the day of the folder's test.
//!
//! A test date bounds only what is offered, and it is computed when the queue is read: no
//! stored card changes, so another date or none brings the ordinary dates back.

use std::fmt;

use crate::model::{UtcMillis, check_id};
use crate::review::{DAY_MS, ReviewState};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Most characters of a folder's name.
pub const MAX_FOLDER_NAME_CHARS: usize = 60;
/// Most search words of one topic.
pub const MAX_SEARCH_WORDS: usize = 12;
/// Most characters of one search word or phrase.
pub const MAX_SEARCH_WORD_CHARS: usize = 40;

const HOUR_MS: i64 = 60 * 60 * 1000;

/// A value of a folder, a goal or a label that breaks a rule. No learner text in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error, Serialize)]
#[error("{field} {reason}")]
pub struct PlaceError {
    /// The field.
    pub field: &'static str,
    /// What is wrong with it.
    pub reason: &'static str,
}

pub(crate) fn fault(field: &'static str, reason: &'static str) -> PlaceError {
    PlaceError { field, reason }
}

/// A one-line text: not blank, at most `max` characters, no control characters.
pub fn check_line(field: &'static str, s: &str, max: usize) -> Result<(), PlaceError> {
    if s.trim().is_empty() {
        return Err(fault(field, "must not be empty"));
    }
    check_optional_line(field, s, max)
}

/// [`check_line`] for a text that may be missing.
pub fn check_optional_line(field: &'static str, s: &str, max: usize) -> Result<(), PlaceError> {
    if s.chars().nth(max).is_some() {
        return Err(fault(field, "is too long"));
    }
    if s.chars().any(char::is_control) {
        return Err(fault(field, "must not contain control characters"));
    }
    Ok(())
}

// ---------------------------------------------------------------- subjects

/// The subjects of the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs)]
pub enum Subject {
    Languages,
    Mathematics,
    Physics,
    Computing,
    /// Artificial intelligence: machine learning, neural networks, language models.
    Ai,
    Chemistry,
    Biology,
    History,
    Economics,
    /// Also where a topic without a subject is shown.
    Other,
}

impl Subject {
    /// Every subject, in the order of the app.
    pub const ALL: [Subject; 10] = [
        Subject::Languages,
        Subject::Mathematics,
        Subject::Physics,
        Subject::Computing,
        Subject::Ai,
        Subject::Chemistry,
        Subject::Biology,
        Subject::History,
        Subject::Economics,
        Subject::Other,
    ];

    /// Its name on the wire and in storage.
    pub fn as_str(self) -> &'static str {
        match self {
            Subject::Languages => "languages",
            Subject::Mathematics => "mathematics",
            Subject::Physics => "physics",
            Subject::Computing => "computing",
            Subject::Ai => "ai",
            Subject::Chemistry => "chemistry",
            Subject::Biology => "biology",
            Subject::History => "history",
            Subject::Economics => "economics",
            Subject::Other => "other",
        }
    }

    /// The subject of that name.
    pub fn parse(s: &str) -> Option<Subject> {
        Subject::ALL.into_iter().find(|x| x.as_str() == s)
    }

    /// The subject of a built-in topic or ready lesson (`sine`, or its pack `atlas.sine`). A
    /// new lesson is added here with the subject it has in ui/src/lib/lessons/registry.ts.
    pub fn of_topic(topic: &str) -> Option<Subject> {
        match topic.strip_prefix("atlas.").unwrap_or(topic) {
            "sine" | "parabola" | "slope" | "solids" | "functions" | "derivative"
            | "chain-rule" | "integral" | "vectors" | "matrices" | "eigenvectors"
            | "exponential" | "probability" | "bayes" => Some(Subject::Mathematics),
            "harmonic" | "ohm" => Some(Subject::Physics),
            "binary-search" | "powers-of-two" | "complexity" | "recursion" | "hash-table"
            | "graphs" => Some(Subject::Computing),
            "linear-regression" | "loss" | "gradient-descent" | "neuron" | "backpropagation"
            | "overfitting" | "softmax" | "embeddings" | "attention" | "transformer" => {
                Some(Subject::Ai)
            }
            _ => None,
        }
    }
}

/// Where a review or a list looks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Scope {
    /// Every topic of a subject, in folders or not.
    Subject {
        /// The subject.
        subject: Subject,
    },
    /// The topics of one folder.
    Folder {
        /// The folder.
        folder_id: String,
    },
}

impl Scope {
    /// Whether a topic at `place` belongs here.
    pub fn holds(&self, place: &Place) -> bool {
        match self {
            Scope::Subject { subject } => place.subject.unwrap_or(Subject::Other) == *subject,
            Scope::Folder { folder_id } => place.folder_id.as_ref() == Some(folder_id),
        }
    }
}

/// The place of a topic as it is shown.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    /// Its subject; `None` until someone chose one.
    pub subject: Option<Subject>,
    /// Its folder, when there is one.
    pub folder_id: Option<String>,
}

/// What is known about the place of a topic, from the strongest to the weakest.
#[derive(Debug, Clone, Default)]
pub struct PlaceFacts<'a> {
    /// The learner's own choice: a subject and maybe a folder.
    pub chosen: Option<(Subject, Option<&'a str>)>,
    /// The folder of that choice, when it is known here: its subject and whether it is
    /// still there.
    pub folder: Option<(Subject, bool)>,
    /// The subject the naming model gave.
    pub label: Option<Subject>,
    /// The built-in topic.
    pub topic: Option<&'a str>,
}

/// The place of a topic. A folder decides the subject, also after it was deleted: its
/// topics stay where they were seen. A folder that is not known here is no folder.
pub fn place_of(f: &PlaceFacts<'_>) -> Place {
    let Some((own, folder_id)) = f.chosen else {
        return Place {
            subject: f.label.or_else(|| f.topic.and_then(Subject::of_topic)),
            folder_id: None,
        };
    };
    match (folder_id, f.folder) {
        (Some(id), Some((subject, there))) => Place {
            subject: Some(subject),
            folder_id: there.then(|| id.to_owned()),
        },
        _ => Place {
            subject: Some(own),
            folder_id: None,
        },
    }
}

/// Checks the values of a folder.
pub fn check_folder(name: &str, test_date: Option<&str>) -> Result<Option<LocalDate>, PlaceError> {
    check_line("folder.name", name, MAX_FOLDER_NAME_CHARS)?;
    test_date
        .map(|d| LocalDate::parse(d).ok_or(fault("folder.test_date", "must be a date YYYY-MM-DD")))
        .transpose()
}

/// Checks the search words of a topic: bounded in number and length, none twice.
pub fn check_words(words: &[String]) -> Result<(), PlaceError> {
    if words.len() > MAX_SEARCH_WORDS {
        return Err(fault("words", "are more than 12"));
    }
    for (i, w) in words.iter().enumerate() {
        check_line("words", w, MAX_SEARCH_WORD_CHARS)?;
        let same = |x: &String| x.to_lowercase() == w.to_lowercase();
        if words[..i].iter().any(same) {
            return Err(fault("words", "repeat"));
        }
    }
    Ok(())
}

/// Checks an identifier of a folder or a goal.
pub fn check_place_id(field: &'static str, id: &str) -> Result<(), PlaceError> {
    check_id(id).map_err(|_| fault(field, "must be 1-64 characters of A-Z a-z 0-9 . _ -"))
}

// ---------------------------------------------------------------- calendar

/// A day of the calendar, without a time zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct LocalDate(i64);

impl LocalDate {
    /// Reads `YYYY-MM-DD`, years 2000 to 2199. `None` for anything else, also for a day
    /// that does not exist.
    pub fn parse(s: &str) -> Option<LocalDate> {
        let b = s.as_bytes();
        if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
            return None;
        }
        let number = |r: std::ops::Range<usize>| {
            b[r].iter().try_fold(0i64, |n, d| {
                d.is_ascii_digit().then(|| n * 10 + i64::from(d - b'0'))
            })
        };
        let (y, m, d) = (number(0..4)?, number(5..7)?, number(8..10)?);
        let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
        let days = match m {
            4 | 6 | 9 | 11 => 30,
            2 => 28 + i64::from(leap),
            1..=12 => 31,
            _ => return None,
        };
        if !(2000..=2199).contains(&y) || !(1..=days).contains(&d) {
            return None;
        }
        // Days since 1970-01-01, counting years from March.
        let (y, m) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
        let of_year = (153 * m + 2) / 5 + d - 1;
        Some(LocalDate(
            y * 365 + y / 4 - y / 100 + y / 400 + of_year - 719_468,
        ))
    }

    /// The day that starts at `day_start`, the learner's local midnight in UTC. The offset
    /// of the time zone is read from it as one between UTC-10 and UTC+13; the few places
    /// outside (UTC-11, UTC+14) share their midnight with a day of these and are read as it.
    pub fn of_day_start(day_start: UtcMillis) -> LocalDate {
        LocalDate(day_start.0.saturating_add(13 * HOUR_MS).div_euclid(DAY_MS))
    }

    /// Whole days from `earlier` to this day.
    pub fn days_since(self, earlier: LocalDate) -> i64 {
        self.0 - earlier.0
    }
}

impl fmt::Display for LocalDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let z = self.0 + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = yoe + era * 400 + i64::from(m <= 2);
        write!(f, "{y:04}-{m:02}-{:02}", doy - (153 * mp + 2) / 5 + 1)
    }
}

/// The start of the day `days` after the one that starts at `day_start` (1 or more). An
/// hour is added: a clock change on the way makes a day 23 or 25 hours long, and the result
/// must neither fall into the day before nor be shown as it.
fn day_after(day_start: UtcMillis, days: i64) -> UtcMillis {
    day_start.plus_millis(days.saturating_mul(DAY_MS).saturating_add(HOUR_MS))
}

/// Whether the last answer of a card was right, without help, and given at `from` or later.
fn right_since(state: &ReviewState, from: UtcMillis) -> bool {
    state.last_utc >= from && state.last_grade.is_some_and(crate::firm::is_right)
}

/// The latest moment a card may be offered when its folder has a test on `test`: the start
/// of the day before. With the test today or tomorrow that is now, for everything that was
/// not answered right since the start of the day before the test: such an answer is enough,
/// and the test asks for the card no more (`None`; its own due time still counts). On the
/// day of the test the day before is counted as 24 hours. After the test the date says
/// nothing.
pub fn offered_by(state: &ReviewState, test: LocalDate, day_start: UtcMillis) -> Option<UtcMillis> {
    match test.days_since(LocalDate::of_day_start(day_start)) {
        i64::MIN..=-1 => None,
        0 if right_since(state, day_start.plus_millis(-DAY_MS)) => None,
        1 if right_since(state, day_start) => None,
        0 | 1 => Some(day_start),
        left => Some(day_after(day_start, left - 1)),
    }
}
