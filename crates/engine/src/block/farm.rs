//! Farming, food processing and automation blocks (`FARM-FIELD`..`LOGIC-BENCH`, ids 290–304):
//! - `FARMLAND` (290): flat tilled loam soil created by tilling dirt or turf (drops `DIRT`, not directly placeable).
//! - `MILL` (291): 2×2×2 electric mill: any crop into Flour, Vegetable Oil, Vegetable Protein and Bran (`FOOD-SYM`).
//! - `GRAIN_SILO` (292): 2×2×4 galvanized bulk agricultural silo storing up to 1,000 t of a single crop/feed/staple.
//! - `FARM_DEPOT` (293): 2×2×2 electric farm depot dispatching an animated mobile tractor/combine over a 16×16 field.
//! - `SPRINKLER` (294): 1×1×1 piped rotary sprinkler irrigating farmland within a 6-block radius.
//! - `POWER_BREAKER` (295): 1×1×1 controllable power switchgear that opens/closes a sub-grid from sensors/channels.
//! - `GROW_LIGHT` (296): 1×1×1 full-spectrum horticultural LED lamp (10 kW) lighting shaded or indoor crops.
//! - `HEATER` (297): 1×1×1 electric greenhouse convector heater (15 kW) warming enclosed greenhouses (+18°C).
//! - `PASTURE_GATE` (298): 1×1×1 livestock pasture gate-post anchoring a fenced grazing pen, feed trough, and product chute.
//! - `WOOD_FENCE` (299): solid see-through split-rail timber fence enclosing livestock grazing pastures.
//! - `DAIRY` (300): 2×2×2 electric creamery: Milk into Cheese, Butter and Whey.
//! - `ABATTOIR` (301): 2×2×2 electric meatworks: any livestock crate into its meat, Animal Fat and Bone Meal.
//! - `FISHING_PLATFORM` (302): 2×2×2 electric lift-net hut on pilings over a fishing ground: whole fish.
//! - `FISH_HOUSE` (303): 2×2×2 electric fish house: any whole fish into Fish Fillet, Fish Oil and Fishmeal.
//! - `LOGIC_BENCH` (304): 5×1×1 desk that sets logic puzzles and tries the circuit wired between its posts.

use super::make::{all, cube, machine, pillar};
use super::{sound, tex, BlockDef, BlockId, Render, DIRT};

/// Tilled farmland soil block (drops `DIRT`, not directly placeable).
pub const FARMLAND: BlockId = 290;
/// 2×2×2 electric Mill (`factory/process/food.rs`, wide block paired with `MILL_ITEM`).
pub const MILL: BlockId = 291;
/// 2×2×4 galvanized Grain Silo storing tonnes (`factory/process/bulk.rs`, wide block paired with `GRAIN_SILO_ITEM`).
pub const GRAIN_SILO: BlockId = 292;
/// 2×2×2 electric Farm Depot with mobile tractor/combine (`factory/process/farm_depot/`, paired with `FARM_DEPOT_ITEM`).
pub const FARM_DEPOT: BlockId = 293;
/// 1×1×1 piped rotary Sprinkler (`factory/process/sprinkler.rs`, paired with `SPRINKLER_ITEM`).
pub const SPRINKLER: BlockId = 294;
/// 1×1×1 controllable Power Breaker switchgear (`factory/pole.rs`, paired with `POWER_BREAKER_ITEM`).
pub const POWER_BREAKER: BlockId = 295;
/// 1×1×1 full-spectrum electric Grow Light (`factory/process/grow_light.rs`, paired with `GROW_LIGHT_ITEM`).
pub const GROW_LIGHT: BlockId = 296;
/// 1×1×1 electric Greenhouse Heater (`factory/process/heater.rs`, paired with `HEATER_ITEM`).
pub const HEATER: BlockId = 297;
/// 1×1×1 livestock Pasture Gate (`factory/process/pasture_gate.rs`, paired with `PASTURE_GATE_ITEM`).
pub const PASTURE_GATE: BlockId = 298;
/// Solid split-rail Wood Fence (`FARM-STOCK`, paired with `WOOD_FENCE_ITEM`).
pub const WOOD_FENCE: BlockId = 299;

/// True if a horizontal neighbour block connects rails to a thin 3D [`WOOD_FENCE`] post.
#[inline]
pub fn connects_wood_fence(b: BlockId) -> bool {
    matches!(b, WOOD_FENCE | PASTURE_GATE | super::RAILING)
        || super::is_door(b)
        || (super::SOLID[b as usize] && !super::is_leaves(b))
}
/// 2×2×2 electric Dairy creamery (`factory/process/food.rs`, paired with `DAIRY_ITEM`).
pub const DAIRY: BlockId = 300;
/// 2×2×2 electric Abattoir meatworks (`factory/process/food.rs`, paired with `ABATTOIR_ITEM`).
pub const ABATTOIR: BlockId = 301;
/// 2×2×2 electric Fishing Platform (`factory/process/fishing.rs`, paired with `FISHING_PLATFORM_ITEM`).
pub const FISHING_PLATFORM: BlockId = 302;
/// 2×2×2 electric Fish House (`factory/process/food.rs`, paired with `FISH_HOUSE_ITEM`).
pub const FISH_HOUSE: BlockId = 303;

/// 5×1×1 Logic Bench (`factory/process/bench/`, paired with `LOGIC_BENCH_ITEM`).
pub const LOGIC_BENCH: BlockId = 304;

pub const FARM_COUNT: usize = 15;

pub(super) const FARM_DEFS: [BlockDef; FARM_COUNT] = [
    BlockDef {
        placeable: false,
        ..cube("Farmland", 0.45, pillar(tex::DIRT, tex::FARMLAND_TOP, tex::DIRT), DIRT, sound::DIRT)
    },
    BlockDef {
        sound: sound::STONE,
        ..machine("Mill", true, 1.0, pillar(tex::MILL_STONE, tex::MILL_STONE, tex::FRAME), MILL)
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
        ..machine("Abattoir", true, 1.0, pillar(tex::STEEL, tex::BEEF_CUT, tex::FRAME), ABATTOIR)
    },
    BlockDef {
        sound: sound::WOOD,
        ..machine("Fishing Platform", true, 0.8, pillar(tex::PLANKS, tex::PLANKS, tex::FRAME), FISHING_PLATFORM)
    },
    BlockDef {
        sound: sound::WOOD,
        ..machine("Fish House", true, 1.0, pillar(tex::PLANKS, tex::GRAIN_SILO_ROOF, tex::FRAME), FISH_HOUSE)
    },
    BlockDef {
        sound: sound::WOOD,
        ..machine("Logic Bench", true, 0.8, pillar(tex::PLANKS, tex::PLANKS, tex::FRAME), LOGIC_BENCH)
    },
];
