//! Variants of a task (schema 2): more versions of the same skill with other numbers or
//! another example, each with its own prompt, hint, answer and catalogued wrong answers.
//! A review shows them in turn, so a task cannot be answered from memory.
//!
//! A variant follows every rule of the task it belongs to. It keeps the identifier, the
//! title, the prerequisites, the scene and the sources of the task, takes the same kind of
//! answer and is asked with other words than every version before it. Version 0 is the
//! task itself; the variants are 1, 2, ... in the author's order.

use super::v2::{Checker, Loc, TaskParts, graded_pairs, obj};
use super::{IssueKind, Pack, Task, TaskView, is_guessable};
use crate::answer::normalize_text;
use crate::model::TaskId;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// Most variants of one task, besides the task itself.
pub const MAX_VARIANTS: usize = 4;

/// The variants of every task that has some.
pub(super) type Variants = BTreeMap<TaskId, Vec<Task>>;

/// Reads the variants of the tasks that are valid themselves; a faulty task is reported
/// first and alone.
pub(super) fn read(c: &mut Checker, pack: &Map<String, Value>, parts: &[TaskParts]) -> Variants {
    let mut out = Variants::new();
    let tasks = pack.get("tasks").and_then(Value::as_array);
    for (i, (v, part)) in tasks.into_iter().flatten().zip(parts).enumerate() {
        let (Some(list), Some(base)) = (v.get("variants"), &part.task) else {
            continue;
        };
        let at = Loc::task(i).child("variants");
        let Some(list) = c.array(list, &at, 0, MAX_VARIANTS) else {
            continue;
        };
        let mut prompts = vec![normalize_text(&base.prompt, false)];
        let mut found = Vec::new();
        for (k, v) in list.iter().enumerate() {
            found.extend(c.variant(v, &at.idx(k), base, &mut prompts));
        }
        if !found.is_empty() {
            out.insert(base.id.clone(), found);
        }
    }
    out
}

impl Checker {
    fn variant(
        &mut self,
        v: &Value,
        at: &Loc,
        base: &Task,
        prompts: &mut Vec<String>,
    ) -> Option<Task> {
        let before = self.count();
        let m = self.object(v, at)?;
        self.fields(m, at, &["prompt", "hint"], &["answer", "misconceptions"]);
        let (prompt, hint) = self.wording(m, at);
        if let Some(p) = &prompt {
            let plain = normalize_text(p, false);
            if prompts.contains(&plain) {
                self.push(&at.child("prompt"), IssueKind::VariantPromptRepeated);
            }
            prompts.push(plain);
        }
        let (answer, misconceptions) = self.graded(m, at, base.scene.as_ref(), true);
        if let Some(a) = &answer
            && (a.kind_name() != base.answer.kind_name()
                || is_guessable(a) != is_guessable(&base.answer))
        {
            self.push(
                &at.child("answer"),
                IssueKind::VariantKind {
                    expected: base.answer.kind_name(),
                },
            );
        }
        if self.count() != before {
            return None;
        }
        Some(Task {
            prompt: prompt?,
            hint: hint?,
            answer: answer?,
            misconceptions: misconceptions?,
            ..base.clone()
        })
    }
}

/// The canonical form of the variants of a task.
pub(super) fn value(variants: &[Task]) -> Value {
    variants.iter().map(|t| obj(graded_pairs(t))).collect()
}

impl Pack {
    /// How many versions a task has, itself included: 1 for a task without variants, 0
    /// for a task the pack does not have.
    pub fn versions(&self, id: &TaskId) -> usize {
        self.resolve(id)
            .map_or(0, |_| 1 + self.variants.get(id).map_or(0, Vec::len))
    }

    /// A version of a task: 0 is the task itself ([`Pack::resolve`]), then its variants.
    /// `None` for a version the task does not have.
    pub fn version(&self, id: &TaskId, number: u8) -> Option<&Task> {
        match usize::from(number).checked_sub(1) {
            None => self.resolve(id),
            Some(i) => self.variants.get(id)?.get(i),
        }
    }

    /// Whether any task has variants (an older application cannot read such a pack).
    pub fn has_variants(&self) -> bool {
        !self.variants.is_empty()
    }

    /// Marks the view of a task of this pack that comes back in other versions
    /// ([`TaskView::varies`]). It says neither how many nor which.
    pub fn with_varies(&self, mut view: TaskView) -> TaskView {
        view.varies = self.versions(&view.id) > 1;
        view
    }
}
