//! The cookstove block (id 306, MEAL-STOVE): a 1×1×1 fuelled manual stove paired with `STOVE_ITEM` in
//! `item::WIDE_BLOCK_ITEMS`. Portless like the Smelter (`factory/process/stove.rs`), usable by hand or with belts.

use super::make::{machine, pillar};
use super::{tex, BlockDef, BlockId};

pub const STOVE: BlockId = 306;

pub const STOVE_COUNT: usize = 1;

pub(super) const STOVE_DEFS: [BlockDef; STOVE_COUNT] =
    [machine("Camp Stove", true, 1.0, pillar(tex::SMELTER_SIDE, tex::SMELTER_TOP, tex::STONE_BRICKS), STOVE)];
