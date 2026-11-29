//! Placed logs as pillars (playtest 2026-11-29): a placed log is no part of any tree's skeleton (`node.rs`) but a
//! full-thickness upright post joining only the placed logs straight above and below it, so logs set beside each other
//! or beside a tree stand as separate pillars. Tree wood ignores pillars (`node.rs` `log`), and a pillar on the ground
//! has no root flare (`logs.rs`). To make another block a pillar: add it to `pillar`.

use super::node::{radii, Node, Nodes};
use crate::block::{BlockId, LOG};
use crate::mesher::tree_grid::TreeGrid;

/// Whether `b` is a placed log: the oak's `LOG`, which players place (grown trees use their own wood since generator
/// 12; older worlds' oaks are straight `LOG` trunks, pillars too).
pub fn pillar(b: BlockId) -> bool {
    b == LOG
}

/// The pillar node of the placed log `block` at `c`: its cell, full thickness, never leafy.
pub fn pillar_node(c: [i32; 3], block: BlockId) -> Node {
    let centre = [c[0] as f32 + 0.5, c[1] as f32 + 0.5, c[2] as f32 + 0.5];
    Node { corner: c, width: 1, centre, radius: radii(block).1, block, leafy: false, trunk: true }
}

/// The placed logs straight below and above pillar `n`, into `out`.
pub fn pillar_joins(g: &TreeGrid, n: &Node, nodes: &mut Nodes, out: &mut Vec<Node>) {
    let c = n.corner;
    for b in [[c[0], c[1] - 1, c[2]], [c[0], c[1] + 1, c[2]]] {
        if pillar(g.at(b[0], b[1], b[2])) {
            out.push(nodes.of(g, b));
        }
    }
}
