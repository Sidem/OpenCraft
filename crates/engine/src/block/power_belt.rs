//! Power Belt block (id 289): a tiered flat conveyor belt with a single-pole power terminal, letting power poles on
//! different sides of a contiguous belt network bridge losslessly (`factory/belt_power/`). Paired with
//! `POWER_BELT_ITEM` in `item::WIDE_BLOCK_ITEMS` and tiered Mk1–Mk4 in `factory/tiers.rs`.
//! To add a block after this one: a set file of its own like this, joined in `defs.rs` and counted in `BLOCK_COUNT`.

use super::make::{machine, pillar};
use super::{tex, BlockDef, BlockId};

pub const POWER_BELT: BlockId = 289;

pub const POWER_BELT_COUNT: usize = 1;

pub(super) const POWER_BELT_DEFS: [BlockDef; POWER_BELT_COUNT] =
    [machine("Power Belt", false, 0.35, pillar(tex::FRAME, tex::BELT_TOP, tex::FRAME), POWER_BELT)];
