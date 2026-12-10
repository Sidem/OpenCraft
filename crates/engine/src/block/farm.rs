//! Farming, food processing and automation blocks (`FARM-FIELD`..`LOGIC-CTRL`, ids 290–298):
//! - `FARMLAND` (290): flat tilled loam soil created by tilling dirt or turf (drops `DIRT`, not directly placeable).
//! - `MILL` (291): 2×2×2 electric grain mill (wheat/barley → 75% flour + 25% bran; rice → milled rice + bran).
//! - `BAKERY` (292): 2×2×2 brick bread oven (burner + piped water: flour + water → bread at 1.45 kg/kg flour).
//! - `OIL_PRESS` (293): 2×2×2 electric screw press (soybeans → 20% soy oil + 80% high-protein soymeal).
//! - `GRAIN_SILO` (294): 2×2×4 galvanized bulk agricultural silo storing up to 1,000 t of a single crop/feed/staple.
//! - `FARM_DEPOT` (295): 2×2×2 electric farm depot dispatching an animated mobile tractor/combine over a 16×16 field.
//! - `SPRINKLER` (296): 1×1×1 piped rotary sprinkler irrigating farmland within a 6-block radius.
//! - `POWER_BREAKER` (297): 1×1×1 controllable power switchgear that opens/closes a sub-grid from sensors/channels.
//! - `GROW_LIGHT` (298): 1×1×1 full-spectrum horticultural LED lamp (10 kW) lighting shaded or indoor crops.
//! - `HEATER` (299): 1×1×1 electric greenhouse convector heater (15 kW) warming enclosed greenhouses (+18°C).
//! - `PASTURE_GATE` (300): 1×1×1 livestock pasture gate-post anchoring a fenced grazing pen, feed trough, and product chute.
//! - `WOOD_FENCE` (301): solid see-through split-rail timber fence enclosing livestock grazing pastures.
//! - `DAIRY` (302): 2×2×2 electric creamery churning Milk into Cheese or Butter + Whey.
//! - `ABATTOIR` (303): 2×2×2 electric meatworks processing Livestock Crates into Meat, Hides, Bone/Blood Meal & Tallow.

use super::make::{all, cube, machine, pillar};
use super::{sound, tex, BlockDef, BlockId, Render, DIRT};

/// Tilled farmland soil block (drops `DIRT`, not directly placeable).
pub const FARMLAND: BlockId = 290;
/// 2×2×2 electric Grain Mill (`factory/process/food.rs`, wide block paired with `MILL_ITEM`).
pub const MILL: BlockId = 291;
/// 2×2×2 brick Bakery oven (`factory/process/food.rs`, wide block paired with `BAKERY_ITEM`).
pub const BAKERY: BlockId = 292;
/// 2×2×2 electric Oil Press (`factory/process/food.rs`, wide block paired with `OIL_PRESS_ITEM`).
pub const OIL_PRESS: BlockId = 293;
/// 2×2×4 galvanized Grain Silo storing tonnes (`factory/process/bulk.rs`, wide block paired with `GRAIN_SILO_ITEM`).
pub const GRAIN_SILO: BlockId = 294;
/// 2×2×2 electric Farm Depot with mobile tractor/combine (`factory/process/farm_depot/`, paired with `FARM_DEPOT_ITEM`).
pub const FARM_DEPOT: BlockId = 295;
/// 1×1×1 piped rotary Sprinkler (`factory/process/sprinkler.rs`, paired with `SPRINKLER_ITEM`).
pub const SPRINKLER: BlockId = 296;
/// 1×1×1 controllable Power Breaker switchgear (`factory/pole.rs`, paired with `POWER_BREAKER_ITEM`).
pub const POWER_BREAKER: BlockId = 297;
/// 1×1×1 full-spectrum electric Grow Light (`factory/process/grow_light.rs`, paired with `GROW_LIGHT_ITEM`).
pub const GROW_LIGHT: BlockId = 298;
/// 1×1×1 electric Greenhouse Heater (`factory/process/heater.rs`, paired with `HEATER_ITEM`).
pub const HEATER: BlockId = 299;
/// 1×1×1 livestock Pasture Gate (`factory/process/pasture_gate.rs`, paired with `PASTURE_GATE_ITEM`).
pub const PASTURE_GATE: BlockId = 300;
/// Solid split-rail Wood Fence (`FARM-STOCK`, paired with `WOOD_FENCE_ITEM`).
pub const WOOD_FENCE: BlockId = 301;

/// True if a horizontal neighbour block connects rails to a thin 3D [`WOOD_FENCE`] post.
#[inline]
pub fn connects_wood_fence(b: BlockId) -> bool {
    matches!(b, WOOD_FENCE | PASTURE_GATE | super::RAILING)
        || super::is_door(b)
        || (super::SOLID[b as usize] && !super::is_leaves(b))
}
/// 2×2×2 electric Dairy creamery (`factory/process/food.rs`, paired with `DAIRY_ITEM`).
pub const DAIRY: BlockId = 302;
/// 2×2×2 electric Abattoir meatworks (`factory/process/food.rs`, paired with `ABATTOIR_ITEM`).
pub const ABATTOIR: BlockId = 303;

pub const FARM_COUNT: usize = 14;

pub(super) const FARM_DEFS: [BlockDef; FARM_COUNT] = [
    BlockDef {
        placeable: false,
        ..cube("Farmland", 0.45, pillar(tex::DIRT, tex::FARMLAND_TOP, tex::DIRT), DIRT, sound::DIRT)
    },
    BlockDef {
        sound: sound::STONE,
        ..machine("Grain Mill", true, 1.0, pillar(tex::MILL_STONE, tex::MILL_STONE, tex::FRAME), MILL)
    },
    BlockDef {
        sound: sound::STONE,
        ..machine("Bakery", true, 1.0, pillar(tex::BAKERY_BRICK, tex::BAKERY_BRICK, tex::FRAME), BAKERY)
    },
    BlockDef {
        sound: sound::METAL,
        ..machine("Oil Press", true, 1.0, pillar(tex::PRESS_BRASS, tex::STEEL, tex::FRAME), OIL_PRESS)
    },
    BlockDef {
        sound: sound::METAL,
        ..machine("Grain Silo", true, 1.2, pillar(tex::GRAIN_SILO_STEEL, tex::GRAIN_SILO_ROOF, tex::FRAME), GRAIN_SILO)
    },
    BlockDef {
        sound: sound::METAL,
        ..machine("Farm Depot", true, 1.0, pillar(tex::TRACTOR_GREEN, tex::GRAIN_SILO_ROOF, tex::FRAME), FARM_DEPOT)
    },
    BlockDef {
        sound: sound::METAL,
        ..machine("Sprinkler", true, 0.5, pillar(tex::PIPE_WATER, tex::MAT_BRASS, tex::FRAME), SPRINKLER)
    },
    BlockDef {
        sound: sound::METAL,
        ..machine("Power Breaker", true, 0.6, pillar(tex::MAT_GUNMETAL, tex::MAT_BRASS, tex::FRAME), POWER_BREAKER)
    },
    BlockDef {
        sound: sound::METAL,
        ..machine("Grow Light", true, 0.5, pillar(tex::STEEL, tex::GROW_DIODE, tex::GROW_DIODE), GROW_LIGHT)
    },
    BlockDef {
        sound: sound::METAL,
        ..machine("Greenhouse Heater", true, 0.6, pillar(tex::STEEL, tex::MAT_BRASS, tex::MAT_GUNMETAL), HEATER)
    },
    BlockDef {
        sound: sound::WOOD,
        ..machine("Pasture Gate", true, 0.6, pillar(tex::PLANKS, tex::MAT_BRASS, tex::FRAME), PASTURE_GATE)
    },
    BlockDef {
        render: Render::Cutout,
        solid: true,
        ..cube("Wood Fence", 0.5, all(tex::WOOD_FENCE), WOOD_FENCE, sound::WOOD)
    },
    BlockDef {
        sound: sound::METAL,
        ..machine("Dairy", true, 1.0, pillar(tex::MILK_CHURN, tex::STEEL, tex::FRAME), DAIRY)
    },
    BlockDef {
        sound: sound::METAL,
        ..machine("Abattoir", true, 1.0, pillar(tex::STEEL, tex::MEAT_CUT, tex::FRAME), ABATTOIR)
    },
];
