//! The one help ladder: Focus, Principle, Example, Solution.
//!
//! Each level does a different job, so a higher level is never a longer version of a
//! lower one:
//!
//! | level | job | what it may contain |
//! |---|---|---|
//! | Focus | directs attention | which quantity or parameter to look at, never a value |
//! | Principle | states the rule that applies | the rule in words, not applied to the task |
//! | Example | shows the mechanism on another instance | other data, never the task's answer |
//! | Solution | explains the task itself | the answer and its steps, after a confirmation |
//!
//! Levels come strictly in this order, one per explicit request. A level the task does
//! not have is skipped and never replaced by a higher one: a task without a safe
//! example goes from Principle to the confirmation of the Solution, not to a diluted
//! solution under the name of an example.
//!
//! The position on the ladder is derived from the recorded help, not stored beside it,
//! so the two cannot disagree. Whether the learner got help at all is a separate fact
//! (a tutor reply is help, but not a level).

use serde::{Deserialize, Serialize};

/// A level of the ladder, lowest first.
///
/// Stored names. Data written before the single ladder called the first level
/// `attention` and the level that showed the answer of the task itself
/// `worked_example`. Those names stay the stored form of [`HintLevel::Focus`] and
/// [`HintLevel::Solution`], so that an old record reads as what it was (a shown
/// solution) and is written back unchanged: reading and saving old data never rewrites
/// it. `focus` and `solution` are accepted on input as well.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HintLevel {
    /// Where to look.
    #[serde(rename = "attention", alias = "focus")]
    Focus,
    /// The rule that applies.
    Principle,
    /// The mechanism on another instance with other data.
    Example,
    /// The solution of the task itself. Needs every lower level the task has and a
    /// separate one-time confirmation.
    #[serde(rename = "worked_example", alias = "solution")]
    Solution,
}

impl HintLevel {
    /// Every level, lowest first.
    pub const ALL: [HintLevel; 4] = [
        HintLevel::Focus,
        HintLevel::Principle,
        HintLevel::Example,
        HintLevel::Solution,
    ];
}

/// Which levels a task instance has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rungs {
    /// A quantity or parameter to point at.
    pub focus: bool,
    /// A rule in words.
    pub principle: bool,
    /// A safe example on another instance.
    pub example: bool,
    /// A verified solution of the task.
    pub solution: bool,
}

impl Rungs {
    /// Whether the instance has `level`.
    pub fn has(self, level: HintLevel) -> bool {
        match level {
            HintLevel::Focus => self.focus,
            HintLevel::Principle => self.principle,
            HintLevel::Example => self.example,
            HintLevel::Solution => self.solution,
        }
    }
}

/// The next level: the lowest one the instance has above the highest level shown so
/// far (`shown`). `None` when nothing is left. The ladder never goes back down, so a
/// level below `shown` that was never shown stays skipped.
pub fn next(rungs: Rungs, shown: Option<HintLevel>) -> Option<HintLevel> {
    HintLevel::ALL
        .into_iter()
        .find(|l| rungs.has(*l) && shown.is_none_or(|s| *l > s))
}

/// The position of `next` among the four levels (0 for Focus ... 3 for Solution), or 4
/// when nothing is left. This is what a tutor request carries instead of a count of
/// hints: a count cannot tell a skipped level from a shown one.
pub fn position(next: Option<HintLevel>) -> u8 {
    match next {
        Some(HintLevel::Focus) => 0,
        Some(HintLevel::Principle) => 1,
        Some(HintLevel::Example) => 2,
        Some(HintLevel::Solution) => 3,
        None => 4,
    }
}

/// Longest authored text of one level, in characters.
pub const MAX_LEVEL_TEXT_CHARS: usize = 2000;
/// Most steps of an authored solution.
pub const MAX_SOLUTION_STEPS: usize = 12;

/// Authored texts of the levels a task alone cannot give, resolved for one instance
/// when its session begins. Packs of schema 2 have none: their sessions have no Example
/// level, and their Solution is the verified answer without steps.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Authored {
    /// Where to look, in words (a task whose answer is not a scene state has no
    /// parameter to point at).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus: Option<String>,
    /// The mechanism shown on another instance with other data. It must not name the
    /// task's answer; the pack validator checks that where the text is authored.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub example: Option<String>,
    /// The steps of the solution of this instance, in order: what is given, what is
    /// asked, why this method, the work, the check.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub steps: Vec<String>,
}

impl Authored {
    /// Whether nothing is authored.
    pub fn is_empty(&self) -> bool {
        self.focus.is_none() && self.example.is_none() && self.steps.is_empty()
    }

    /// Checks the bounds: no empty text, nothing longer than the limits.
    pub fn check(&self) -> Result<(), &'static str> {
        let ok = |t: &String| !t.trim().is_empty() && t.chars().count() <= MAX_LEVEL_TEXT_CHARS;
        if self.focus.as_ref().is_some_and(|t| !ok(t)) {
            return Err("the focus text is empty or too long");
        }
        if self.example.as_ref().is_some_and(|t| !ok(t)) {
            return Err("the example text is empty or too long");
        }
        if self.steps.len() > MAX_SOLUTION_STEPS || !self.steps.iter().all(ok) {
            return Err("a solution step is empty or too long, or there are too many");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every set of levels and every highest shown level: the next one is the lowest
    /// available above it, absent levels are skipped, nothing is returned twice.
    #[test]
    fn next_is_the_lowest_available_level_above_the_shown_one() {
        for bits in 0u8..16 {
            let rungs = Rungs {
                focus: bits & 1 != 0,
                principle: bits & 2 != 0,
                example: bits & 4 != 0,
                solution: bits & 8 != 0,
            };
            let available: Vec<HintLevel> = HintLevel::ALL
                .into_iter()
                .filter(|l| rungs.has(*l))
                .collect();
            // Walking the ladder visits exactly the available levels, in order.
            let mut walked = Vec::new();
            let mut shown = None;
            while let Some(l) = next(rungs, shown) {
                walked.push(l);
                shown = Some(l);
            }
            assert_eq!(walked, available, "{rungs:?}");
            // From any shown level (also one the instance does not have, as in old data).
            for s in HintLevel::ALL {
                let expect = available.iter().copied().find(|l| *l > s);
                assert_eq!(next(rungs, Some(s)), expect, "{rungs:?} after {s:?}");
            }
        }
    }

    #[test]
    fn position_counts_skipped_levels() {
        let no_focus = Rungs {
            focus: false,
            principle: true,
            example: false,
            solution: true,
        };
        assert_eq!(position(next(no_focus, None)), 1);
        assert_eq!(position(next(no_focus, Some(HintLevel::Principle))), 3);
        assert_eq!(position(next(no_focus, Some(HintLevel::Solution))), 4);
    }

    #[test]
    fn stored_level_names_are_the_ones_old_data_has() {
        let read = |s: &str| serde_json::from_str::<HintLevel>(s).unwrap();
        let write = |l: HintLevel| serde_json::to_string(&l).unwrap();
        // Old data reads as what it was and is written back byte for byte.
        for (name, level) in [
            ("\"attention\"", HintLevel::Focus),
            ("\"principle\"", HintLevel::Principle),
            ("\"example\"", HintLevel::Example),
            ("\"worked_example\"", HintLevel::Solution),
        ] {
            assert_eq!(read(name), level);
            assert_eq!(write(level), name);
        }
        assert_eq!(read("\"focus\""), HintLevel::Focus);
        assert_eq!(read("\"solution\""), HintLevel::Solution);
    }

    #[test]
    fn authored_texts_are_bounded() {
        assert!(Authored::default().check().is_ok());
        let long = "x".repeat(MAX_LEVEL_TEXT_CHARS + 1);
        for bad in [
            Authored {
                focus: None,
                example: Some(" ".into()),
                steps: vec![],
            },
            Authored {
                focus: None,
                example: Some(long.clone()),
                steps: vec![],
            },
            Authored {
                focus: None,
                example: None,
                steps: vec![long],
            },
            Authored {
                focus: None,
                example: None,
                steps: vec!["s".into(); MAX_SOLUTION_STEPS + 1],
            },
        ] {
            assert!(bad.check().is_err(), "{bad:?}");
        }
    }
}
