//! Placed logs of every wood but the oak (ids 276–284, playtest 2026-11-29): a birch, pine, palm, cherry, baobab,
//! acacia, redwood, eucalyptus or bamboo log set down by a player, in `OTHER_WOODS` order. Each is a wide block paired
//! with its wood's log item (`item::FIRST_WOOD_LOG` on) in `item::WIDE_BLOCK_ITEMS`, and drops that item.
//!
//! Invariants: a placed log is a log (`forest::is_log`: leaves hang on it, the mesher draws it round) but never a grown
//! tree's wood (`forest::is_tree_wood`): it mines block by block like the oak's `LOG` and is drawn as a pillar
//! (`mesher/logs/pillar.rs`) as thick as its species' trunk. Its look is its species' bark (`trees::layers`).
//! To add a wood: append its id here, its row in `PLACED_LOG_DEFS`, its tree log in `TREE_LOGS`, its pair in
//! `WIDE_BLOCK_ITEMS`, and point its item's `places` at it (`item.rs`).

use super::make::{cube, pillar};
use super::trees::{layers, *};
use super::{sound, tex, BlockDef, BlockId, BIRCH_LOG};

pub const PLACED_LOG_FIRST: BlockId = 276;
pub const PLACED_BIRCH_LOG: BlockId = 276;
pub const PLACED_PINE_LOG: BlockId = 277;
pub const PLACED_PALM_LOG: BlockId = 278;
pub const PLACED_CHERRY_LOG: BlockId = 279;
pub const PLACED_BAOBAB_LOG: BlockId = 280;
pub const PLACED_ACACIA_LOG: BlockId = 281;
pub const PLACED_REDWOOD_LOG: BlockId = 282;
pub const PLACED_EUCALYPTUS_LOG: BlockId = 283;
pub const PLACED_BAMBOO: BlockId = 284;

pub const PLACED_LOG_COUNT: usize = 9;

/// Whether `b` is one of these placed logs (the oak's `LOG` is not: see `forest::is_placed_log`).
#[inline]
pub const fn is_placed_species_log(b: BlockId) -> bool {
    b >= PLACED_LOG_FIRST && b < PLACED_LOG_FIRST + PLACED_LOG_COUNT as BlockId
}

/// The grown tree's log of the same wood (its thickness for the pillar; `b` must be a placed species log).
pub const fn tree_log_of(b: BlockId) -> BlockId {
    TREE_LOGS[(b - PLACED_LOG_FIRST) as usize]
}

/// Each placed log's tree log, in id order.
const TREE_LOGS: [BlockId; PLACED_LOG_COUNT] =
    [BIRCH_LOG, PINE_LOG, PALM_LOG, CHERRY_LOG, BAOBAB_LOG, ACACIA_LOG, REDWOOD_LOG, EUCALYPTUS_LOG, BAMBOO];

/// A placed log: its species' bark round it, the oak's rings on its ends; drops itself (its wood's log item).
const fn placed(name: &'static str, side: u16, id: BlockId) -> BlockDef {
    cube(name, 0.9, pillar(side, tex::LOG_TOP, tex::LOG_TOP), id, sound::WOOD)
}

pub(super) const PLACED_LOG_DEFS: [BlockDef; PLACED_LOG_COUNT] = [
    placed("Birch Log", tex::BIRCH_SIDE, PLACED_BIRCH_LOG),
    placed("Pine Log", layers::PINE_SIDE, PLACED_PINE_LOG),
    placed("Palm Log", layers::PALM_SIDE, PLACED_PALM_LOG),
    placed("Cherry Log", layers::CHERRY_SIDE, PLACED_CHERRY_LOG),
    placed("Baobab Log", layers::BAOBAB_SIDE, PLACED_BAOBAB_LOG),
    placed("Acacia Log", layers::ACACIA_SIDE, PLACED_ACACIA_LOG),
    placed("Redwood Log", layers::REDWOOD_SIDE, PLACED_REDWOOD_LOG),
    placed("Eucalyptus Log", layers::EUCALYPTUS_SIDE, PLACED_EUCALYPTUS_LOG),
    placed("Bamboo", layers::BAMBOO_SIDE, PLACED_BAMBOO),
];
