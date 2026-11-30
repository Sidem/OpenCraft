//! The ore washer (Milestone 10): a compact 1×1×1 ported processor that takes only *crushed* ore (`Pick::ByInput`,
//! `Category::Washing`), so the crusher stays the first step of the chain and raw ore does not fit. Three crushed ore
//! (back inlet) and a unit of water (blue pipe inlet on the left, `steam.rs`) make four washed ore at the front and a
//! tailings block at the right-hand hatch, which belts must take away (a full hatch stops it, the status naming the
//! tailings). Washed ore smelts one for one, so raw ore gives 1.0 ingots, crushed 1.5 and washed 2.0
//! (`recipes/machine.rs`); the crusher grinds tailings to sand. Tailings are also a plain fill block for the Planner.
//!
//! To wash another ore: a washed item, a `Washing` recipe row, and the smelter's (or machine's) row for it.

use crate::block::{tex, AIR, MACHINE_PART, WASHER};
use crate::world::World;

use super::super::footprint::{Footprint, Port, Role, Side, Which};
use super::super::Factory;
use super::model::{part, round, round_x, Look, Part};
use super::parts::SMALL_DISPLAY;
use super::{Energy, Pick, ProcessSpec, ProcessTier};
use crate::recipes::Category;

#[cfg(test)]
mod tests;

pub const WASHER_SPEC: ProcessSpec = ProcessSpec {
    block: WASHER,
    categories: &[Category::Washing],
    pick: Pick::ByInput,
    buffers: [1, 0, 1],
    side: 1,
    tiers: &[ProcessTier { energy: Energy::Electric, speed: 1000, fuel: 0, power: 60 }],
    footprint: Footprint {
        size: [1, 1, 1],
        ports: &[
            Port { side: Side::Back, role: Role::In, cell: Which::All },
            Port { side: Side::Front, role: Role::Out, cell: Which::All },
            Port { side: Side::Right, role: Role::Side, cell: Which::All },
            Port { side: Side::Left, role: Role::Water, cell: Which::Nth(0) },
        ],
    },
    verb: "Washing",
    products: "washed ore",
    waiting: "Waiting for crushed iron, copper or bauxite",
    map_colour: 0x4f9a98,
    compute: 0,
    parts: &WASHER_PARTS,
};

const BODY: [u16; 3] = [tex::WASHER_TOP, tex::WASHER_SIDE, tex::FRAME];

/// Compact 1×1×1 vertical hydro-scrubber: a bolted plinth, a riveted marine-teal settling tank recessed cleanly behind
/// the Back/Front/Right belt ports and Left water inlet, a shimmering wash-water basin, twin bronze trunnion brackets
/// cradling a perforated stainless trommel drum, a vertical water riser from the left pipe coupling into an overhead
/// spray bar, a status lamp, and the top product display.
const WASHER_PARTS: [Part; 11] = [
    part([0.0, -0.46, 0.0], [0.92, 0.08, 0.92], Look::Band(tex::FRAME)),
    part([0.0, -0.22, 0.0], [0.76, 0.40, 0.76], Look::Tex(BODY)),
    part([0.0, -0.01, 0.0], [0.64, 0.02, 0.64], Look::Tex([tex::WATER; 3])),
    part([-0.27, 0.14, 0.0], [0.06, 0.28, 0.42], Look::Tex([tex::FRAME, tex::MAT_BRASS, tex::FRAME])),
    part([0.27, 0.14, 0.0], [0.06, 0.28, 0.42], Look::Tex([tex::FRAME, tex::MAT_BRASS, tex::FRAME])),
    round_x([0.0, 0.20, 0.0], [0.48, 0.38, 0.38], Look::Tex([tex::MAT_BRASS, tex::WASHER_TOP, tex::MAT_BRASS])),
    round([-0.37, 0.16, 0.0], [0.11, 0.56, 0.11], Look::Tex([tex::STEEL, tex::PIPE_WATER, tex::STEEL])),
    round_x([-0.03, 0.43, 0.0], [0.66, 0.09, 0.09], Look::Tex([tex::MAT_BRASS, tex::PIPE_WATER, tex::MAT_BRASS])),
    part([0.0, 0.46, 0.0], [0.40, 0.04, 0.38], Look::Tex([tex::STEEL, tex::FRAME, tex::FRAME])),
    part([0.33, 0.34, 0.28], [0.09, 0.08, 0.09], Look::Lamp),
    part([0.0, 0.70, 0.0], SMALL_DISPLAY, Look::Product),
];

impl Factory {
    /// Saves before version 99 stood ore washers 2×2×2: each keeps its anchor cell and its other seven `MACHINE_PART`
    /// cells are cleared to air.
    pub(in crate::factory) fn shrink_old_washers(&self, world: &mut World) {
        const OLD: Footprint = Footprint { size: [2, 2, 2], ports: &[] };
        for p in self.processors.iter().filter(|p| p.spec.block == WASHER) {
            for c in OLD.cells(p.pos, p.dir).into_iter().skip(1) {
                if world.block_anywhere_or_generate(c) == MACHINE_PART {
                    world.set_block_anywhere(c, AIR);
                }
            }
        }
    }
}
