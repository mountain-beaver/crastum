//! Which channels of a scene are open for a task at a stage of its episode (SCN-2,
//! SCN-3). One table for every subject and host: a closed channel is absent from what
//! the core returns, so no host can show it by mistake.

use crate::pack::family::{Capability, Interaction, Meta, Objective};
use std::collections::BTreeSet;

/// Where the episode of a task is, as far as its scene is concerned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// The task is not finished and, in a prediction, nothing is committed yet.
    Before,
    /// A prediction is committed and the learner tests it on the model.
    Observing,
    /// The episode is finished.
    Done,
}

/// The capabilities open besides the frame, which is always drawn.
///
/// | objective, interaction | before | after the prediction is fixed | after the end |
/// |---|---|---|---|
/// | measure, direct | all | | all |
/// | recall, direct | `open` of the task | | all |
/// | any, prediction | `open` of the task | all | all |
pub fn allowed(meta: &Meta, stage: Stage) -> BTreeSet<Capability> {
    let all = || Capability::ALL.iter().copied().collect();
    match stage {
        Stage::Observing | Stage::Done => all(),
        Stage::Before => {
            if meta.interaction == Interaction::Direct && meta.objective == Objective::Measure {
                all()
            } else {
                meta.open.iter().copied().collect()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta(objective: Objective, interaction: Interaction, open: &[Capability]) -> Meta {
        Meta {
            objective,
            interaction,
            open: open.to_vec(),
            ..Meta::default()
        }
    }

    #[test]
    fn the_policy_table() {
        let all: BTreeSet<Capability> = Capability::ALL.iter().copied().collect();
        let geometry: BTreeSet<Capability> = [Capability::Geometry].into_iter().collect();
        // measure, direct: everything at once.
        let m = meta(Objective::Measure, Interaction::Direct, &[]);
        assert_eq!(allowed(&m, Stage::Before), all);
        assert_eq!(allowed(&m, Stage::Done), all);
        // recall, direct: only what the task opens until the end.
        let r = meta(Objective::Recall, Interaction::Direct, &[]);
        assert!(allowed(&r, Stage::Before).is_empty());
        assert_eq!(allowed(&r, Stage::Done), all);
        let r = meta(
            Objective::Recall,
            Interaction::Direct,
            &[Capability::Geometry],
        );
        assert_eq!(allowed(&r, Stage::Before), geometry);
        // a prediction, whatever the objective: closed until it is fixed.
        for objective in [Objective::Recall, Objective::Measure] {
            let p = meta(objective, Interaction::Predict, &[Capability::Geometry]);
            assert_eq!(allowed(&p, Stage::Before), geometry);
            assert_eq!(allowed(&p, Stage::Observing), all);
            assert_eq!(allowed(&p, Stage::Done), all);
        }
    }
}
