//! The bed (id 305, REST): a wide block paired with `BED_ITEM` in `item::WIDE_BLOCK_ITEMS`. It always stands as a
//! bottom half slab (`shape::SLAB_B2`, set when placed: `rest/bed.rs`), so the mesher, the aim and the body's collision
//! treat it like any slab and it needs no model of its own: a straw mattress under a wool cover on a plank frame. Using
//! it lies the player down (`rest/`).

use super::make::cube;
use super::{sound, tex, BlockDef, BlockId};

pub const BED: BlockId = 305;

pub const BED_COUNT: usize = 1;

pub(super) const BED_DEFS: [BlockDef; BED_COUNT] = [cube(
    "Bed",
    0.5,
    [tex::PLANKS, tex::PLANKS, tex::WOOL_FLEECE, tex::PLANKS, tex::PLANKS, tex::PLANKS],
    BED,
    sound::WOOD,
)];
