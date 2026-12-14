//! The bed (id 305, REST): a 2×1×1 block paired with `BED_ITEM` in `item::WIDE_BLOCK_ITEMS`. Both cells hold `BED`
//! with `shape::bed_foot(dir)` and `shape::bed_head(dir)` (`rest/mod.rs`), rendered as a sculpted timber-and-wool 3D
//! bed (`rest/bed_view.rs`) with low bed collision (`shape/boxes.rs`). Using it at night lies the player down.

use super::make::machine;
use super::{sound, tex, BlockDef, BlockId};

pub const BED: BlockId = 305;

pub const BED_COUNT: usize = 1;

pub(super) const BED_DEFS: [BlockDef; BED_COUNT] = [BlockDef {
    sound: sound::WOOD,
    ..machine(
        "Bed",
        true,
        0.5,
        [tex::PLANKS, tex::PLANKS, tex::WOOL_FLEECE, tex::PLANKS, tex::PLANKS, tex::PLANKS],
        BED,
    )
}];
