//! Camp Stove processor (`MEAL-STOVE`, `block::STOVE`): 1×1×1 fuelled manual stove cooking ready-to-eat player meals
//! (`Category::Cooking`). Portless (`SINGLE`, like the Smelter): no dedicated input/output gates or port indicators,
//! loaded by hand or connected to belts on any side, with clear recipe selection (`Pick::Chosen`) so mixed recipes
//! never steal reserved food and full output stops cleanly before spending fuel or ingredients.

use crate::block::{tex, STOVE};
use crate::recipes::Category;

use super::super::footprint::SINGLE;
use super::model::{part, round, Look, Part};
use super::specs::{Energy, Pick, ProcessSpec, ProcessTier};

/// 1×1×1 fuelled Camp Stove (`block::STOVE`): 2 input slots (supports mixed meals), 1 fuel slot, 1 bounded output slot.
pub(super) const STOVE_SPEC: ProcessSpec = ProcessSpec {
    block: STOVE,
    categories: &[Category::Cooking],
    pick: Pick::Chosen,
    buffers: [2, 1, 1],
    side: 0,
    tiers: &[ProcessTier { energy: Energy::Burner, speed: 1000, fuel: 400, power: 0 }],
    footprint: SINGLE,
    verb: "Cooking",
    products: "meals",
    waiting: "Choose a meal recipe and add ingredients + fuel",
    map_colour: 0xd97706,
    compute: 0,
    parts: &STOVE_PARTS,
};

/// Cast-iron & firebrick camp stove (zero coplanar faces): hearth plinth, brick firebox body, front cast-iron
/// firebox door with glowing ember grate, brass handle, dark iron cooktop plate, copper cooking pot with lid,
/// rear stovepipe chimney, product display, and status lamp.
const STOVE_PARTS: [Part; 12] = [
    part([0.0, -0.44, 0.0], [0.92, 0.12, 0.92], Look::Tex([tex::STONE_BRICKS; 3])),
    part([0.0, -0.10, -0.02], [0.80, 0.56, 0.76], Look::Tex([tex::SMELTER_TOP, tex::SMELTER_SIDE, tex::STONE_BRICKS])),
    part([0.0, 0.21, -0.02], [0.86, 0.06, 0.82], Look::Tex([tex::MAT_GUNMETAL; 3])),
    // Front firebox frame & grate.
    part([0.0, -0.14, 0.37], [0.46, 0.34, 0.04], Look::Tex([tex::FRAME; 3])),
    part([0.0, -0.16, 0.395], [0.34, 0.22, 0.02], Look::Lamp),
    part([0.16, -0.04, 0.405], [0.08, 0.04, 0.03], Look::Tex([tex::MAT_BRASS; 3])),
    // Stovetop cooking pot with brass lid knob.
    round([-0.22, 0.30, 0.04], [0.32, 0.12, 0.32], Look::Tex([tex::TERRACOTTA, tex::MAT_BRASS, tex::MAT_GUNMETAL])),
    round([-0.22, 0.375, 0.04], [0.34, 0.03, 0.34], Look::Tex([tex::MAT_GUNMETAL; 3])),
    round([-0.22, 0.405, 0.04], [0.08, 0.03, 0.08], Look::Tex([tex::MAT_BRASS; 3])),
    // Rear stovepipe chimney flue.
    round([0.26, 0.33, -0.26], [0.16, 0.18, 0.16], Look::Tex([tex::SOOT, tex::MAT_GUNMETAL, tex::MAT_GUNMETAL])),
    // Product display (sits flush on the cooktop at y = 0.24, clear from all 16 directions) & status lamp.
    part([0.16, 0.42, 0.14], [0.36, 0.36, 0.36], Look::Product),
    part([-0.34, 0.28, 0.34], [0.10, 0.08, 0.08], Look::Lamp),
];
