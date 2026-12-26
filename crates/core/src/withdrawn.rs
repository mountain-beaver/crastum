//! Tasks the learner took out of the review ("Something is wrong here", D-135). The mark lies
//! beside the pack, which never changes. A withdrawn task is not asked again and says nothing
//! about the learner; its history stays and counts again once the task is put back.
//!
//! Every derivation that reads the history takes the marks as an argument, so that none can
//! forget them.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::assessment::Item;
use crate::model::{PackId, TaskId};
use crate::schedule::Card;

/// Why the learner withdrew a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WithdrawReason {
    /// The answer it calls right is wrong.
    Answer,
    /// It cannot be understood.
    Unclear,
    /// It is not about the topic.
    OffTopic,
}

impl WithdrawReason {
    /// The word it is stored as.
    pub fn as_str(self) -> &'static str {
        match self {
            WithdrawReason::Answer => "answer",
            WithdrawReason::Unclear => "unclear",
            WithdrawReason::OffTopic => "off_topic",
        }
    }

    /// The reason of a stored word; none for a word of a later build.
    pub fn parse(s: &str) -> Option<WithdrawReason> {
        [
            WithdrawReason::Answer,
            WithdrawReason::Unclear,
            WithdrawReason::OffTopic,
        ]
        .into_iter()
        .find(|r| r.as_str() == s)
    }
}

/// The two parts of a skill, `pack/task`; none for what is no skill.
pub fn skill_parts(skill: &str) -> Option<(PackId, TaskId)> {
    let (pack, task) = skill.split_once('/')?;
    Some((PackId::new(pack).ok()?, TaskId::new(task).ok()?))
}

/// The withdrawn tasks, by pack and task: every revision and every variant of them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Withdrawn(BTreeSet<(PackId, TaskId)>);

impl Withdrawn {
    /// Reads skills (`pack/task`). What is no skill names no task and is left out.
    pub fn of<'a>(skills: impl IntoIterator<Item = &'a str>) -> Withdrawn {
        Withdrawn(skills.into_iter().filter_map(skill_parts).collect())
    }

    /// Whether the task is withdrawn.
    pub fn holds(&self, pack: &PackId, task: &TaskId) -> bool {
        // The set is nearly always empty: no key is built then.
        !self.0.is_empty() && self.0.contains(&(pack.clone(), task.clone()))
    }

    /// The cards that are still asked, and those that are not.
    pub fn split(&self, cards: Vec<Card>) -> (Vec<Card>, Vec<Card>) {
        cards
            .into_iter()
            .partition(|c| !self.holds(&c.pack, &c.task))
    }

    /// The items of a check drawn from `pack` that are still asked.
    pub fn live_items(&self, pack: &PackId, mut items: Vec<Item>) -> Vec<Item> {
        items.retain(|i| !self.holds(pack, &i.id));
        items
    }

    /// The same for one pack of a mixed check: none when everything it had is withdrawn, so
    /// the other packs are still asked.
    pub fn live_group(&self, pack: &PackId, items: Vec<Item>) -> Option<Vec<Item>> {
        let had = !items.is_empty();
        let left = self.live_items(pack, items);
        (!had || !left.is_empty()).then_some(left)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_skills_name_a_withdrawn_task() {
        let w = Withdrawn::of(["p-1/t-1", "p-1", "", "/t", "p 1/t", "p-2/t-1"]);
        assert_eq!(w.0.len(), 2);
        let id = |p: &str, t: &str| (PackId::new(p).unwrap(), TaskId::new(t).unwrap());
        let (p, t) = id("p-1", "t-1");
        assert!(w.holds(&p, &t));
        let (p, t) = id("p-1", "t-2");
        assert!(!w.holds(&p, &t));
    }

    #[test]
    fn a_reason_reads_back() {
        for r in ["answer", "unclear", "off_topic"] {
            assert_eq!(
                WithdrawReason::parse(r).map(WithdrawReason::as_str),
                Some(r)
            );
        }
        assert_eq!(WithdrawReason::parse("later"), None);
    }
}
