//! The prerequisite graph of a schema 2 pack: cycles, unreachable goals and orphan tasks.
//!
//! Packs have at most [`crate::limits::MAX_TASKS`] tasks, so the transitive closure is
//! computed directly (Floyd–Warshall on a boolean matrix, at most 10⁶ steps), without
//! recursion. Every result lists tasks in pack order, so reports are deterministic.

/// What the graph analysis found. Indices are task positions in the pack.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct GraphReport {
    /// Each strongly connected group of tasks that require each other, in pack order.
    pub cycles: Vec<Vec<usize>>,
    /// Goals (indices into the goal list) that can never be unlocked.
    pub unreachable_goals: Vec<usize>,
    /// Tasks that are neither a goal nor a prerequisite of one.
    pub orphans: Vec<usize>,
}

/// `requires[i]` lists the known prerequisites of task `i`; `broken[i]` is true when task
/// `i` names a prerequisite that does not exist; `goals` are task indices.
pub(super) fn analyze(requires: &[Vec<usize>], broken: &[bool], goals: &[usize]) -> GraphReport {
    let n = requires.len();
    // reach[i][j]: task i (transitively) requires task j.
    let mut reach = vec![vec![false; n]; n];
    for (i, reqs) in requires.iter().enumerate() {
        for &j in reqs {
            if j < n {
                reach[i][j] = true;
            }
        }
    }
    for k in 0..n {
        for i in 0..n {
            if reach[i][k] {
                for j in 0..n {
                    if reach[k][j] {
                        reach[i][j] = true;
                    }
                }
            }
        }
    }
    let in_cycle: Vec<bool> = (0..n).map(|i| reach[i][i]).collect();

    let mut report = GraphReport::default();
    let mut grouped = vec![false; n];
    for i in 0..n {
        if in_cycle[i] && !grouped[i] {
            let group: Vec<usize> = (0..n)
                .filter(|&j| j == i || (reach[i][j] && reach[j][i]))
                .collect();
            for &j in &group {
                grouped[j] = true;
            }
            report.cycles.push(group);
        }
    }

    let blocked = |t: usize| in_cycle[t] || broken.get(t).copied().unwrap_or(false);
    for (gi, &g) in goals.iter().enumerate() {
        if g < n && (blocked(g) || (0..n).any(|j| reach[g][j] && blocked(j))) {
            report.unreachable_goals.push(gi);
        }
    }

    let mut needed = vec![false; n];
    for &g in goals.iter().filter(|&&g| g < n) {
        needed[g] = true;
        for j in 0..n {
            if reach[g][j] {
                needed[j] = true;
            }
        }
    }
    report.orphans = (0..n).filter(|&t| !needed[t]).collect();
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chain_is_clean() {
        // 0 <- 1 <- 2, goal 2.
        let r = analyze(&[vec![], vec![0], vec![1]], &[false; 3], &[2]);
        assert_eq!(r, GraphReport::default());
    }

    #[test]
    fn cycles_are_grouped_and_block_goals() {
        // 0 <- 1 <-> 2 ; 3 requires 2 ; goals 3 and 0.
        let r = analyze(
            &[vec![], vec![0, 2], vec![1], vec![2]],
            &[false; 4],
            &[3, 0],
        );
        assert_eq!(r.cycles, vec![vec![1, 2]]);
        assert_eq!(r.unreachable_goals, vec![0]);
        assert!(r.orphans.is_empty());
    }

    #[test]
    fn broken_prerequisites_block_goals_and_orphans_are_found() {
        // 1 names a missing task; 2 leads nowhere.
        let r = analyze(&[vec![], vec![0], vec![]], &[false, true, false], &[1]);
        assert_eq!(r.unreachable_goals, vec![0]);
        assert_eq!(r.orphans, vec![2]);
        assert!(r.cycles.is_empty());
    }
}
