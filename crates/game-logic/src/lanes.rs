//! Lane layout of a quest's stage graph, in the manner of a git log graph.
//!
//! One row per stage, in the quest's progress order. Each row says which lane
//! its stage sits on and which connectors cross the row, so the app can draw
//! the graph with plain boxes and lines.

use dhayavar_model::QuestGraph;
use std::collections::BTreeSet;
use std::ops::Range;

/// One row of the graph: stage `node` on lane `lane` (0 is the main lane).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneRow {
    pub lane: u8,
    pub node: u32,
    /// A line comes in from above on this lane (the stage has a prerequisite).
    pub top: bool,
    /// A line leaves below on this lane (the stage leads on).
    pub bottom: bool,
    /// Other lanes whose lines run straight through this row.
    pub pass: Vec<u8>,
    /// Lanes that start here: the stage also leads to stages on these lanes.
    pub fork_to: Vec<u8>,
    /// Lanes that end here: lines from these lanes join this stage.
    pub merge_from: Vec<u8>,
    /// The stage finishes the quest (an END node at the tip of its lane).
    pub end: bool,
    /// Which branch the stage and each connector of this row belong to.
    pub branch: RowBranches,
}

/// Branch ids of one row. A branch starts at a stage with no incoming line or
/// at a fork, and follows each stage's first onward line; a line that merges
/// into another stage ends its branch. Ids are unique within a quest.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RowBranches {
    /// The branch of the stage itself.
    pub node: u32,
    /// Branches of the lines in `pass`, in the same order.
    pub pass: Vec<u32>,
    /// Branches of the lines in `fork_to`, in the same order.
    pub fork_to: Vec<u32>,
    /// Branches of the lines in `merge_from`, in the same order.
    pub merge_from: Vec<u32>,
}

/// Lays `graph` out. Stages with no incoming edge start on lane 0 when it is
/// free, in progress order; otherwise on the lowest free lane. A stage that
/// several lines reach sits on the lowest of their lanes and the others merge
/// into it. Edges that do not point forward are ignored.
pub fn layout(graph: &QuestGraph) -> Vec<LaneRow> {
    let n = graph.nodes.len();
    // slots[lane] = the stage the line on that lane is heading for.
    let mut slots: Vec<Option<u32>> = Vec::new();
    let mut rows = Vec::with_capacity(n);

    let mut out: Vec<Vec<u32>> = vec![Vec::new(); n];
    for &(from, to) in &graph.edges {
        let (f, t) = (from as usize, to as usize);
        if f < t && t < n && !out[f].contains(&to) {
            out[f].push(to);
        }
    }
    for targets in &mut out {
        targets.sort_unstable();
    }

    let free_lane = |slots: &mut Vec<Option<u32>>, skip: &[usize]| -> usize {
        let lane = (0..slots.len()).find(|l| slots[*l].is_none() && !skip.contains(l));
        lane.unwrap_or_else(|| {
            slots.push(None);
            slots.len() - 1
        })
    };

    // slot_branch[lane] = the branch of the line on that lane (parallel to `slots`).
    let mut slot_branch: Vec<u32> = Vec::new();
    let mut next_branch = 0u32;

    for v in 0..n as u32 {
        let incoming: Vec<usize> = (0..slots.len()).filter(|&l| slots[l] == Some(v)).collect();
        let lane = match incoming.first() {
            Some(&l) => l,
            None if slots.first().is_none_or(Option::is_none) => {
                if slots.is_empty() {
                    slots.push(None);
                }
                0
            }
            None => free_lane(&mut slots, &[]),
        };
        slot_branch.resize(slots.len(), 0);
        let node_branch = match incoming.first() {
            Some(&l) => slot_branch[l],
            None => {
                next_branch += 1;
                next_branch - 1
            }
        };
        let merge_from: Vec<usize> = incoming.iter().copied().skip(1).collect();
        let pass: Vec<usize> = (0..slots.len())
            .filter(|&l| l != lane && slots[l].is_some() && !merge_from.contains(&l) && slots[l] != Some(v))
            .collect();
        let pass_branch: Vec<u32> = pass.iter().map(|&l| slot_branch[l]).collect();
        let merge_branch: Vec<u32> = merge_from.iter().map(|&l| slot_branch[l]).collect();
        for &l in incoming.iter() {
            slots[l] = None;
        }
        slots[lane] = None;

        let targets = &out[v as usize];
        let mut fork_to = Vec::new();
        let mut fork_branch = Vec::new();
        for (i, &t) in targets.iter().enumerate() {
            if i == 0 {
                slots[lane] = Some(t);
                slot_branch[lane] = node_branch;
            } else {
                let l = free_lane(&mut slots, &[lane]);
                slot_branch.resize(slots.len(), 0);
                slots[l] = Some(t);
                slot_branch[l] = next_branch;
                fork_branch.push(next_branch);
                next_branch += 1;
                fork_to.push(l);
            }
        }
        let node = &graph.nodes[v as usize];
        rows.push(LaneRow {
            lane: lane as u8,
            node: v,
            top: !incoming.is_empty(),
            bottom: !targets.is_empty(),
            pass: pass.into_iter().map(|l| l as u8).collect(),
            fork_to: fork_to.into_iter().map(|l| l as u8).collect(),
            merge_from: merge_from.into_iter().map(|l| l as u8).collect(),
            end: node.finishes,
            branch: RowBranches { node: node_branch, pass: pass_branch, fork_to: fork_branch, merge_from: merge_branch },
        });
    }
    rows
}

/// The branches to highlight when `branch` is focused: the branch itself,
/// every branch forked from it further down (and the ones forked from those),
/// and every branch that merged into it further up (and the ones that merged
/// into those). Other branches are left out.
pub fn focus_set(rows: &[LaneRow], branch: u32) -> BTreeSet<u32> {
    // (branch it forks from, branch it starts) and (branch that ends, branch it joins).
    let mut forks: Vec<(u32, u32)> = Vec::new();
    let mut merges: Vec<(u32, u32)> = Vec::new();
    for r in rows {
        forks.extend(r.branch.fork_to.iter().map(|&child| (r.branch.node, child)));
        merges.extend(r.branch.merge_from.iter().map(|&feeder| (feeder, r.branch.node)));
    }
    // Each direction is followed on its own: forks only downwards, merges only
    // upwards, so a child's other feeders and a feeder's other children stay out.
    let reach = |links: &[(u32, u32)]| {
        let mut seen = BTreeSet::from([branch]);
        let mut queue = vec![branch];
        while let Some(b) = queue.pop() {
            for &(_, next) in links.iter().filter(|(from, _)| *from == b) {
                if seen.insert(next) {
                    queue.push(next);
                }
            }
        }
        seen
    };
    let merges_up: Vec<(u32, u32)> = merges.iter().map(|&(feeder, target)| (target, feeder)).collect();
    let mut lit = reach(&forks);
    lit.extend(reach(&merges_up));
    lit
}

/// Index ranges of rows a long uninterrupted run lets the page fold into a
/// "N more stages" line. A run is consecutive plain rows on one lane (a line
/// in and out, nothing forking, merging or crossing, not an END); the first
/// and last `keep` rows of a run stay visible.
pub fn collapsible(rows: &[LaneRow], keep: usize) -> Vec<Range<usize>> {
    let plain = |r: &LaneRow| r.top && r.bottom && r.pass.is_empty() && r.fork_to.is_empty() && r.merge_from.is_empty() && !r.end;
    let mut ranges = Vec::new();
    let mut i = 0;
    while i < rows.len() {
        if !plain(&rows[i]) {
            i += 1;
            continue;
        }
        let mut j = i;
        while j + 1 < rows.len() && plain(&rows[j + 1]) && rows[j + 1].lane == rows[i].lane {
            j += 1;
        }
        let len = j - i + 1;
        // Folding must hide at least two rows, or "1 more stage" saves nothing.
        if len >= 2 * keep + 2 {
            ranges.push(i + keep..j + 1 - keep);
        }
        i = j + 1;
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;
    use dhayavar_model::StageNode;

    fn graph(n: usize, edges: &[(u32, u32)], ends: &[usize]) -> QuestGraph {
        QuestGraph {
            nodes: (0..n)
                .map(|i| StageNode {
                    progress: (i as u32 + 1) * 10,
                    xp: 0,
                    finishes: ends.contains(&i),
                    set_by: vec![],
                    needs: vec![],
                })
                .collect(),
            edges: edges.to_vec(),
        }
    }

    /// Rows with the branch ids cleared, to compare the geometry alone.
    fn unbranched(mut rows: Vec<LaneRow>) -> Vec<LaneRow> {
        for r in &mut rows {
            r.branch = RowBranches::default();
        }
        rows
    }

    fn row(lane: u8, node: u32, top: bool, bottom: bool) -> LaneRow {
        LaneRow { lane, node, top, bottom, pass: vec![], fork_to: vec![], merge_from: vec![], end: false, branch: RowBranches::default() }
    }

    #[test]
    fn layout_linear_quest_uses_one_lane() {
        let rows = layout(&graph(3, &[(0, 1), (1, 2)], &[2]));
        let mut last = row(0, 2, true, false);
        last.end = true;
        assert_eq!(unbranched(rows), vec![row(0, 0, false, true), row(0, 1, true, true), last]);
    }

    #[test]
    fn layout_fork_and_merge_rows_match_expected_connectors() {
        // 0 -> 1 -> 3 and 0 -> 2 -> 3, then 3 -> 4.
        let rows = layout(&graph(5, &[(0, 1), (0, 2), (1, 3), (2, 3), (3, 4)], &[4]));
        let mut r0 = row(0, 0, false, true);
        r0.fork_to = vec![1];
        let mut r1 = row(0, 1, true, true);
        r1.pass = vec![1];
        let mut r2 = row(1, 2, true, true);
        r2.pass = vec![0];
        let mut r3 = row(0, 3, true, true);
        r3.merge_from = vec![1];
        let mut r4 = row(0, 4, true, false);
        r4.end = true;
        assert_eq!(unbranched(rows), vec![r0, r1, r2, r3, r4]);
    }

    #[test]
    fn branches_follow_the_first_line_and_start_at_forks() {
        // 0 -> 1 -> 3 and 0 -> 2 -> 3, then 3 -> 4.
        let rows = layout(&graph(5, &[(0, 1), (0, 2), (1, 3), (2, 3), (3, 4)], &[4]));
        let b = |i: usize| rows[i].branch.node;
        assert_eq!(b(0), b(1), "the first onward line keeps the branch");
        assert_eq!(b(1), b(3), "a merge keeps the branch of the lowest lane");
        assert_eq!(b(3), b(4));
        assert_ne!(b(2), b(0), "a fork starts a new branch");
        assert_eq!(rows[0].branch.fork_to, vec![b(2)], "the curve into a fork is the new branch");
        assert_eq!(rows[1].branch.pass, vec![b(2)], "a line running through belongs to its branch");
        assert_eq!(rows[3].branch.merge_from, vec![b(2)], "a merging line keeps its own branch");
    }

    #[test]
    fn branches_of_a_disconnected_stage_are_new() {
        let rows = layout(&graph(4, &[(0, 1), (2, 3)], &[3]));
        let ids: Vec<u32> = rows.iter().map(|r| r.branch.node).collect();
        assert_eq!(ids[0], ids[1]);
        assert_eq!(ids[2], ids[3]);
        assert_ne!(ids[0], ids[2]);
    }


    fn set(rows: &[LaneRow], node: usize) -> Vec<usize> {
        let lit = focus_set(rows, rows[node].branch.node);
        (0..rows.len()).filter(|&i| lit.contains(&rows[i].branch.node)).collect()
    }

    #[test]
    fn focus_lights_forked_children_downstream_but_not_the_parent() {
        // 0 -> 1 -> 3 -> 4 (branch A) and 0 -> 2 (branch B), 2 -> 5 (branch B), 2 -> 6 (branch C).
        let rows = layout(&graph(7, &[(0, 1), (0, 2), (1, 3), (3, 4), (2, 5), (2, 6)], &[4, 5, 6]));
        let (a, b, c) = (rows[0].branch.node, rows[2].branch.node, rows[6].branch.node);
        assert!(a != b && b != c && a != c);
        let lit = |branch| focus_set(&rows, branch).into_iter().collect::<Vec<_>>();
        assert_eq!(lit(a), vec![a, b, c], "A forks B, and B forks C");
        assert_eq!(lit(b), vec![b, c], "B lights its own child but not its parent");
        assert_eq!(lit(c), vec![c]);
    }

    #[test]
    fn focus_lights_branches_that_merged_in_upstream_but_not_the_target_branch() {
        // 0 -> 2 and 1 -> 2 (the second line merges into 2), then 2 -> 3.
        let rows = layout(&graph(4, &[(0, 2), (1, 2), (2, 3)], &[3]));
        assert_eq!(rows[2].branch.merge_from.len(), 1, "stage 1's line merges into stage 2");
        assert_eq!(set(&rows, 2), vec![0, 1, 2, 3], "the merged branch is lit with the branch it joined");
        assert_eq!(set(&rows, 1), vec![1], "a branch that only feeds a merge lights just itself");
    }

    #[test]
    fn focus_follows_forks_only_down_and_merges_only_up() {
        // Diamond: 0 forks 2, both reach 3, then 3 -> 4.
        let rows = layout(&graph(5, &[(0, 1), (0, 2), (1, 3), (2, 3), (3, 4)], &[4]));
        assert_eq!(set(&rows, 0), vec![0, 1, 2, 3, 4], "the main branch lights its child and what merged into it");
        assert_eq!(set(&rows, 2), vec![2], "the forked branch lights only itself");
    }
    #[test]
    fn layout_two_endings_make_two_end_rows() {
        let rows = layout(&graph(3, &[(0, 1), (0, 2)], &[1, 2]));
        let ends: Vec<&LaneRow> = rows.iter().filter(|r| r.end).collect();
        assert_eq!(ends.len(), 2);
        assert!(ends.iter().all(|r| !r.bottom), "an END is the tip of its lane");
        assert_ne!(ends[0].lane, ends[1].lane);
    }

    #[test]
    fn layout_orphan_stage_stays_on_lane_zero_in_order() {
        // Stage 2 has no recovered prerequisite.
        let rows = layout(&graph(4, &[(0, 1), (2, 3)], &[3]));
        assert_eq!(rows.iter().map(|r| (r.node, r.lane)).collect::<Vec<_>>(), [(0, 0), (1, 0), (2, 0), (3, 0)]);
        assert!(!rows[2].top, "an orphan has no line from above");
    }

    #[test]
    fn layout_ignores_edges_that_do_not_point_forward_and_never_panics() {
        let rows = layout(&graph(2, &[(1, 0), (0, 0), (0, 9)], &[]));
        assert_eq!(rows.len(), 2);
        assert!(layout(&QuestGraph::default()).is_empty());
    }

    #[test]
    fn collapsible_folds_the_middle_of_a_long_plain_run() {
        let edges: Vec<(u32, u32)> = (0..9).map(|i| (i, i + 1)).collect();
        let rows = layout(&graph(10, &edges, &[9]));
        // Rows 1..=8 are plain; keeping 2 at each end folds rows 3..7.
        assert_eq!(collapsible(&rows, 2), vec![3..7]);
        assert!(collapsible(&rows, 4).is_empty());
    }
}
