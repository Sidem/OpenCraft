//! The refinery, the cracker, the chemical plant and the electrolyser (Milestone 10): chemistry processors, ordinary recipe machines
//! (`Pick::ByInput`, categories `Distilling` and `Cracking`; the plant is `Pick::Chosen`, `Chemistry`) that also take
//! **water** from a pipe: a blue inlet on the left side (`Role::Water`; `steam.rs` links it and `draw_water` fills
//! the machine's small tank, a few units) and a recipe's `water_use` units are spent when a batch starts. With the
//! tank empty a machine reports `NoWater` and waits.
//!
//! - **Shells go through:** Distil turns 3 crude oil barrels into a naphtha, a diesel and a heavy oil barrel
//!   and a sulfur; Crack turns 2 heavy oil barrels into a naphtha and a diesel barrel. The first output leaves
//!   the front, the others the side hatches on the right (a mixed belt: the player sorts it with filters). A full
//!   stream stops the machine (`Status::OutputFull`, with the stream named), so using or storing every one is the
//!   game. Numbers: docs/TECH_ERAS.md section 6. The plant (plastic, acid, lubricant) hands the empty barrels
//!   back through its side hatch.
//!
//! To add a chemistry machine: a spec row here, a `Category`, a block and a `MACHINES` row.

use crate::block::{tex, CHEMICAL_PLANT, CRACKER, ELECTROLYSER, REFINERY};

use super::super::footprint::{Footprint, Port, Role, Side, Which};
use super::instruments::Drive;
use super::model::{part, round, round_x, Look, Part};
use super::parts::DISPLAY;
use super::{Energy, Pick, ProcessSpec, ProcessTier};
use crate::recipes::Category;

#[cfg(test)]
mod tests;

const IN_BACK: Port = Port { side: Side::Back, role: Role::In, cell: Which::All };
const OUT_FRONT: Port = Port { side: Side::Front, role: Role::Out, cell: Which::All };
const SIDE_RIGHT: Port = Port { side: Side::Right, role: Role::Side, cell: Which::All };

pub const REFINERY_SPEC: ProcessSpec = ProcessSpec {
    block: REFINERY,
    categories: &[Category::Distilling],
    pick: Pick::ByInput,
    buffers: [1, 0, 1],
    side: 3,
    tiers: &[ProcessTier { energy: Energy::Electric, speed: 1000, fuel: 0, power: 150 }],
    footprint: Footprint {
        size: [3, 3, 4],
        ports: &[IN_BACK, OUT_FRONT, SIDE_RIGHT, Port { side: Side::Left, role: Role::Water, cell: Which::Nth(1) }],
    },
    verb: "Distilling",
    products: "naphtha",
    waiting: "Waiting for crude oil barrels",
    map_colour: 0x6a7a8e,
    compute: 0,
    parts: &REFINERY_PARTS,
};

pub const CRACKER_SPEC: ProcessSpec = ProcessSpec {
    block: CRACKER,
    categories: &[Category::Cracking],
    pick: Pick::ByInput,
    buffers: [1, 0, 1],
    side: 1,
    tiers: &[ProcessTier { energy: Energy::Electric, speed: 1000, fuel: 0, power: 90 }],
    footprint: Footprint {
        size: [2, 2, 3],
        ports: &[IN_BACK, OUT_FRONT, SIDE_RIGHT, Port { side: Side::Left, role: Role::Water, cell: Which::Nth(0) }],
    },
    verb: "Cracking",
    products: "naphtha",
    waiting: "Waiting for heavy oil barrels",
    map_colour: 0x96705f,
    compute: 0,
    parts: &CRACKER_PARTS,
};

/// The chemical plant: the player chooses plastic, acid or lubricant in its panel (`Pick::Chosen`). Belts bring the
/// inputs in at the back, the product leaves the front, and plastic's two spare shells the side hatches.
pub const PLANT_SPEC: ProcessSpec = ProcessSpec {
    block: CHEMICAL_PLANT,
    categories: &[Category::Chemistry],
    pick: Pick::Chosen,
    buffers: [3, 0, 1],
    side: 1,
    tiers: &[ProcessTier { energy: Energy::Electric, speed: 1000, fuel: 0, power: 120 }],
    footprint: Footprint {
        size: [3, 2, 3],
        ports: &[IN_BACK, OUT_FRONT, SIDE_RIGHT, Port { side: Side::Left, role: Role::Water, cell: Which::Nth(0) }],
    },
    verb: "Making",
    products: "plastic, acid, lubricant or batteries",
    waiting: "",
    map_colour: 0x5fa88f,
    compute: 0,
    parts: &PLANT_PARTS,
};

/// The electrolyser splits water into hydrogen and oxygen barrels (`Splitting`): empties in at the back, hydrogen out
/// of the front and oxygen from the right-hand hatch.
pub const ELECTROLYSER_SPEC: ProcessSpec = ProcessSpec {
    block: ELECTROLYSER,
    categories: &[Category::Splitting],
    pick: Pick::ByInput,
    buffers: [1, 0, 1],
    side: 1,
    tiers: &[ProcessTier { energy: Energy::Electric, speed: 1000, fuel: 0, power: 500 }],
    footprint: Footprint {
        size: [2, 2, 2],
        ports: &[IN_BACK, OUT_FRONT, SIDE_RIGHT, Port { side: Side::Left, role: Role::Water, cell: Which::Nth(0) }],
    },
    verb: "Splitting",
    products: "hydrogen",
    waiting: "Waiting for empty barrels",
    map_colour: 0x4f86a8,
    compute: 0,
    parts: &ELECTROLYSER_PARTS,
};
const TANK: [u16; 3] = [tex::FRAME, tex::CHEM_SIDE, tex::FRAME];

/// Across 3, deep 2, 3 high (±1.5, ±1, ±1.5): storage tanks, not a house. A banded plinth, a tall and a short round
/// tank with lids behind, a lying tank on a skid in front, a pipe rack over the tank tops with a down pipe, a lamp and
/// the product display on the tall tank's lid.
const PLANT_PARTS: [Part; 14] = [
    part([0.0, -1.4, 0.0], [2.96, 0.2, 1.96], Look::Band(tex::FRAME)),
    round([-0.8, 0.0, -0.35], [1.15, 2.6, 1.15], Look::Tex(TANK)),
    part([-0.8, 1.34, -0.35], [0.8, 0.1, 0.8], FRAME),
    round([0.6, -0.4, -0.35], [1.15, 1.8, 1.15], Look::Tex(TANK)),
    part([0.6, 0.54, -0.35], [0.8, 0.1, 0.8], FRAME),
    round_x([0.3, -1.0, 0.6], [1.8, 0.6, 0.6], Look::Tex(TANK)),
    round_x([-0.1, 0.85, -0.35], [1.4, 0.12, 0.12], STEEL),
    round([0.6, 0.72, -0.35], [0.14, 0.34, 0.14], STEEL),
    part([1.3, -1.15, 0.98], [0.14, 0.1, 0.14], Look::Lamp),
    part([-0.8, 1.69, -0.35], DISPLAY, Look::Product),
    round([-0.8, 0.92, -0.35], [1.21, 0.09, 1.21], Look::Tex([tex::MAT_AETHER; 3])),
    round([0.60, 0.28, -0.35], [1.21, 0.09, 1.21], Look::Tex([tex::MAT_AETHER; 3])),
    part([0.6, 0.92, -0.35], [0.0; 3], Look::Instrument(Drive::Agitator)),
    round_x([0.28, -1.0, 0.60], [0.14, 0.66, 0.66], STEEL),
];

/// The electrolyser's two gas tanks: hydrogen in the machine's blue, oxygen white.
const HYDROGEN_TANK: [u16; 3] = [tex::FRAME, tex::ELECTROLYSER_SIDE, tex::FRAME];
const OXYGEN_TANK: [u16; 3] = [tex::FRAME, tex::PLASTIC, tex::FRAME];

/// Across and deep 2, 2 high (±1): a banded plinth, a low cell bath across the front with a copper bus bar on it,
/// and the two gas tanks the water splits into behind it, hydrogen taller (twice the gas), each with a lid; a lamp,
/// and the product display on the hydrogen tank's lid.
const ELECTROLYSER_PARTS: [Part; 14] = [
    part([0.0, -0.9, 0.0], [1.96, 0.2, 1.96], Look::Band(tex::FRAME)),
    part([0.0, -0.5, 0.45], [1.8, 0.6, 0.9], Look::Tex([tex::ELECTROLYSER_TOP, tex::ELECTROLYSER_SIDE, tex::FRAME])),
    part([0.0, -0.17, 0.45], [1.4, 0.08, 0.14], Look::Tex([tex::COPPER_INGOT; 3])),
    round([-0.48, 0.15, -0.45], [0.85, 1.5, 0.85], Look::Tex(HYDROGEN_TANK)),
    round([-0.48, 0.94, -0.45], [0.6, 0.08, 0.6], FRAME),
    round([0.5, -0.05, -0.45], [0.85, 1.1, 0.85], Look::Tex(OXYGEN_TANK)),
    round([0.5, 0.54, -0.45], [0.6, 0.08, 0.6], FRAME),
    part([0.78, -0.4, 0.92], [0.14, 0.1, 0.14], Look::Lamp),
    part([-0.48, 1.28, -0.45], DISPLAY, Look::Product),
    round([-0.48, -0.692, -0.45], [0.91, 0.204, 0.92], FRAME),
    round([0.50, -0.692, -0.45], [0.91, 0.204, 0.92], FRAME),
    round([-0.48, 0.75, -0.45], [0.89, 0.09, 0.89], Look::Tex([tex::MAT_AETHER; 3])),
    round([0.50, 0.35, -0.45], [0.89, 0.09, 0.89], Look::Tex([tex::MAT_EMBER; 3])),
    part([0.0, -0.11, 0.45], [0.0; 3], Look::Instrument(Drive::Flow)),
];
const REFINERY_BODY: [u16; 3] = [tex::REFINERY_TOP, tex::REFINERY_SIDE, tex::FRAME];
const COLUMN: [u16; 3] = [tex::FRAME, tex::REFINERY_SIDE, tex::FRAME];
const CRACKER_BODY: [u16; 3] = [tex::CRACKER_TOP, tex::CRACKER_SIDE, tex::FRAME];
const STEEL: Look = Look::Tex([tex::STEEL; 3]);
const FRAME: Look = Look::Tex([tex::FRAME; 3]);
const SOOT: Look = Look::Tex([tex::SOOT; 3]);

/// Parts are relative to the footprint's centre (3×3 across, 4 high: ±1.5 and ±2). A banded plinth, a low fired heater
/// across the front with a smoking stack, a tall round distillation column with a platform ring and a slimmer one
/// joined by a pipe bridge, a flare on the slim one that burns while it works, a status lamp and the product display
/// on top of the tall column.
const REFINERY_PARTS: [Part; 18] = [
    part([0.0, -1.9, 0.0], [2.96, 0.2, 2.96], Look::Band(tex::FRAME)),
    part([0.0, -1.35, 0.75], [2.6, 0.9, 1.3], Look::Tex(REFINERY_BODY)),
    part([0.0, -0.86, 0.75], [2.7, 0.08, 1.4], FRAME),
    round([1.0, -0.5, 1.0], [0.24, 0.66, 0.24], SOOT),
    part([1.0, -0.15, 1.0], [0.7, 0.0, 0.0], Look::Smoke),
    round([-0.5, 0.05, -0.55], [1.1, 3.7, 1.1], Look::Tex(COLUMN)),
    part([-0.5, 0.55, -0.55], [1.35, 0.08, 1.35], FRAME),
    round([0.8, -0.35, -0.7], [0.75, 2.9, 0.75], Look::Tex(COLUMN)),
    round_x([0.15, 0.95, -0.62], [1.3, 0.12, 0.12], STEEL),
    part([0.8, 1.2, -0.7], [0.12, 0.2, 0.12], STEEL),
    round([0.8, 1.34, -0.7], [0.24, 0.10, 0.24], SOOT),
    part([1.25, -1.6, 1.42], [0.14, 0.1, 0.14], Look::Lamp),
    part([-0.5, 2.2, -0.55], DISPLAY, Look::Product),
    part([0.8, 1.39, -0.7], [0.0; 3], Look::Instrument(Drive::Flare)),
    round([-0.50, 1.55, -0.55], [1.25, 0.09, 1.25], Look::Tex([tex::MAT_EMBER; 3])),
    round([0.80, 0.42, -0.70], [0.89, 0.10, 0.89], Look::Tex([tex::MAT_EMBER; 3])),
    round([-0.62, -0.32, 0.92], [0.52, 1.0, 0.52], Look::Tex(COLUMN)),
    round([-0.62, 0.18, 0.92], [0.62, 0.10, 0.62], FRAME),
];

/// Across 2 and 3 high (±1 and ±1.5): a banded plinth, a furnace box with a bundle of cracking tubes over its roof, a
/// round reactor column with a cap behind it, a tall flue that smokes while it works, a status lamp and the product
/// display on the column's cap.
const CRACKER_PARTS: [Part; 16] = [
    part([0.0, -1.4, 0.0], [1.96, 0.2, 1.96], Look::Band(tex::FRAME)),
    part([0.0, -0.85, 0.25], [1.8, 0.9, 1.4], Look::Tex(CRACKER_BODY)),
    part([0.0, -0.37, 0.25], [1.9, 0.08, 1.5], FRAME),
    round_x([0.0, -0.265, -0.1], [1.7, 0.14, 0.14], STEEL),
    round_x([0.0, -0.265, 0.25], [1.7, 0.14, 0.14], STEEL),
    round_x([0.0, -0.265, 0.6], [1.7, 0.14, 0.14], STEEL),
    round([-0.45, 0.08, -0.55], [0.8, 2.72, 0.8], Look::Tex(CRACKER_BODY)),
    part([-0.45, 1.48, -0.55], [0.9, 0.08, 0.9], FRAME),
    round([0.55, 0.05, -0.6], [0.28, 2.7, 0.28], SOOT),
    part([0.55, 1.45, -0.6], [0.8, 0.0, 0.0], Look::Smoke),
    part([0.75, -0.55, 0.97], [0.12, 0.08, 0.12], Look::Lamp),
    part([-0.45, 1.82, -0.55], DISPLAY, Look::Product),
    round([0.55, 1.04, -0.6], [0.31, 0.16, 0.31], Look::Tex([tex::MAT_EMBER; 3])),
    round([0.55, 1.36, -0.6], [0.33, 0.10, 0.33], STEEL),
    part([0.0, -0.60, 0.963], [0.88, 0.10, 0.04], Look::Fire(tex::SOOT)),
    round([-0.45, 1.12, -0.55], [0.88, 0.11, 0.88], STEEL),
];
