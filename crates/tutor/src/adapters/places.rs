//! Sends the requests of [`crate::places`]: the name of a topic once, a route with one
//! silent repair; and once each the summary of a topic and a drawing made anew. Every request leaves a meter record; nothing invalid is ever returned.

use atlas_core::goals::GoalDraft;

use super::practice::{PracticeRun, refused, repaired_run};
use super::{Adapter, Cancel};
use crate::chat::VisualBlock;
use crate::chat::recap::{RecapRequest, approved_recap, check_recap};
use crate::chat::redraw::{RedrawRequest, approved_redraw, check_redraw};
use crate::consent::{ApprovedRequest, ConsentError};
use crate::places::{
    GoalRequest, LabelRequest, TopicLabel, approved_goal, approved_label, check_goal, check_label,
    repair_goal,
};

/// Code of a run in which no reply passed its checks.
const INVALID: &str = "invalid_output";

/// Sends the approved request that names a topic.
pub async fn label_run(
    adapter: &dyn Adapter,
    approved: &ApprovedRequest,
    req: &LabelRequest,
    cancel: &Cancel,
) -> PracticeRun<TopicLabel> {
    if !approved_label(approved, req) {
        return refused(approved);
    }
    let never = |_, _: &str, _: &[_]| Err(ConsentError::RepairNotGranted);
    repaired_run(
        adapter,
        approved,
        0,
        INVALID,
        cancel,
        |reply, truncated| check_label(reply, truncated).map_err(Into::into),
        never,
    )
    .await
}

/// Sends the approved request for a route and, when its reply fails the checks, one repair.
pub async fn goal_run(
    adapter: &dyn Adapter,
    first: &ApprovedRequest,
    req: &GoalRequest,
    cancel: &Cancel,
) -> PracticeRun<GoalDraft> {
    let Some(max_repairs) = approved_goal(first, req) else {
        return refused(first);
    };
    repaired_run(
        adapter,
        first,
        max_repairs,
        INVALID,
        cancel,
        |reply, truncated| check_goal(reply, truncated, req).map_err(Into::into),
        |attempt, reply, problems| repair_goal(first, req, attempt, reply, problems),
    )
    .await
}

/// Sends the approved request for the summary of a topic.
pub async fn recap_run(
    adapter: &dyn Adapter,
    approved: &ApprovedRequest,
    req: &RecapRequest,
    cancel: &Cancel,
) -> PracticeRun<String> {
    if !approved_recap(approved, req) {
        return refused(approved);
    }
    let check = |reply: &str, truncated| check_recap(reply, truncated).map_err(Into::into);
    let never = |_, _: &str, _: &[_]| Err(ConsentError::RepairNotGranted);
    repaired_run(adapter, approved, 0, INVALID, cancel, check, never).await
}

/// Sends the approved request for a drawing.
pub async fn redraw_run(
    adapter: &dyn Adapter,
    approved: &ApprovedRequest,
    req: &RedrawRequest,
    cancel: &Cancel,
) -> PracticeRun<VisualBlock> {
    if !approved_redraw(approved, req) {
        return refused(approved);
    }
    let check = |reply: &str, truncated| check_redraw(reply, truncated, req).map_err(Into::into);
    let never = |_, _: &str, _: &[_]| Err(ConsentError::RepairNotGranted);
    repaired_run(adapter, approved, 0, INVALID, cancel, check, never).await
}
