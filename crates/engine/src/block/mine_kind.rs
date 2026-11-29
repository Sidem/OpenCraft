//! Which of four kinds a block is to the hands, so a held mining button stays on one kind (`interaction/hold.rs`):
//! felling a tree or breaking a belt never digs on into the ground below. Placed blocks share their id with natural
//! ones, so a placed dirt or granite block is natural and a placed oak `LOG` is a tree (`docs/DECISIONS.md`).
//! To extend: a new natural block joins `is_natural`, a new tree block `is_tree`/`is_sapling` (`forest.rs`), a new
//! ore `is_ore` (`ores.rs`); anything else is built by default.

use super::*;

/// The kind of block a held mining button keeps to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MineKind {
    /// Trunks, logs, leaves, cactus and saplings: a standing tree and what grows into one.
    Tree,
    /// The ground: soil, sand, rock, ice, bedrock and water.
    Natural,
    /// Deposit ores (`is_ore`).
    Ore,
    /// Everything made: machines, belts, poles, pipes, building blocks, ruins.
    Built,
}

/// The kind of block `id` is to the hands.
pub fn mine_kind(id: BlockId) -> MineKind {
    if is_tree(id) || is_sapling(id) {
        MineKind::Tree
    } else if is_ore(id) {
        MineKind::Ore
    } else if is_natural(id) {
        MineKind::Natural
    } else {
        MineKind::Built
    }
}

/// Ground the world generates that is neither ore nor tree.
fn is_natural(id: BlockId) -> bool {
    matches!(id, STONE | DIRT | GRASS | SAND | BEDROCK | SPENT_ROCK | GRANITE | SANDSTONE | BASALT | ICE | SPRING)
        || (RUSTY_SOIL..=PALE_SAND).contains(&id)
        || id == WATER
        || flow_level(id).is_some()
}
