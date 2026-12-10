//! Food processing machines (`FOOD-MILL`):
//! - `MILL_SPEC` (`block::MILL`, 2×2×2 Electric, 25 kW): grinds wheat/barley into 75% flour + 25% bran, and mills
//!   rice into 75% milled rice + 25% bran (`Category::Milling`; front product, right-side bran hatch).
//! - `BAKERY_SPEC` (`block::BAKERY`, 2×2×2 Burner + piped Water): bakes flour + water into bread at 1.45 kg/kg flour
//!   (`Category::Baking`; fuel burner, left water pipe inlet, front bread outlet).
//! - `OIL_PRESS_SPEC` (`block::OIL_PRESS`, 2×2×2 Electric, 30 kW): presses soybeans into 20% soy oil + 80% soymeal
//!   (`Category::PressingOil`; front soy oil outlet, right-side soymeal hatch).

use crate::block::{tex, ABATTOIR, BAKERY, DAIRY, GRAIN_SILO, MILL, OIL_PRESS};
use crate::recipes::Category;

use super::super::footprint::{Footprint, Port, Role, Side, Which};
use super::model::{part, round, round_x, Look, Part};
use super::specs::{Energy, Pick, ProcessSpec, ProcessTier};

const IN_BACK: Port = Port { side: Side::Back, role: Role::In, cell: Which::All };
const IN_LEFT: Port = Port { side: Side::Left, role: Role::In, cell: Which::All };
const IN_RIGHT: Port = Port { side: Side::Right, role: Role::In, cell: Which::All };
const OUT_FRONT: Port = Port { side: Side::Front, role: Role::Out, cell: Which::All };
const SIDE_RIGHT: Port = Port { side: Side::Right, role: Role::Side, cell: Which::All };
const WATER_LEFT: Port = Port { side: Side::Left, role: Role::Water, cell: Which::Nth(0) };

/// 2×2×2 electric Grain Mill: grain in at the back, flour/milled rice out the front, bran out the right side.
pub(super) const MILL_SPEC: ProcessSpec = ProcessSpec {
    block: MILL,
    categories: &[Category::Milling],
    pick: Pick::ByInput,
    buffers: [1, 0, 1],
    side: 1,
    tiers: &[ProcessTier { energy: Energy::Electric, speed: 1000, fuel: 0, power: 25 }],
    footprint: Footprint { size: [2, 2, 2], ports: &[IN_BACK, OUT_FRONT, SIDE_RIGHT] },
    verb: "Milling",
    products: "flour, milled rice and bran",
    waiting: "Waiting for wheat, barley or rice",
    map_colour: 0xc9b48a,
    compute: 0,
    parts: &MILL_PARTS,
};

/// 2×2×2 brick Bakery oven: flour in at the back, piped water on the left, fuel in the burner, bread out the front.
pub(super) const BAKERY_SPEC: ProcessSpec = ProcessSpec {
    block: BAKERY,
    categories: &[Category::Baking],
    pick: Pick::ByInput,
    buffers: [1, 1, 1],
    side: 0,
    tiers: &[ProcessTier { energy: Energy::Burner, speed: 1000, fuel: 1000, power: 0 }],
    footprint: Footprint { size: [2, 2, 2], ports: &[IN_BACK, OUT_FRONT, WATER_LEFT] },
    verb: "Baking",
    products: "bread",
    waiting: "Waiting for flour, water and fuel",
    map_colour: 0xc86a42,
    compute: 0,
    parts: &BAKERY_PARTS,
};

/// 2×2×2 electric Oil Press: soybeans in at the back, soy oil out the front, high-protein soymeal out the right side.
pub(super) const OIL_PRESS_SPEC: ProcessSpec = ProcessSpec {
    block: OIL_PRESS,
    categories: &[Category::PressingOil],
    pick: Pick::ByInput,
    buffers: [1, 0, 1],
    side: 1,
    tiers: &[ProcessTier { energy: Energy::Electric, speed: 1000, fuel: 0, power: 30 }],
    footprint: Footprint { size: [2, 2, 2], ports: &[IN_BACK, OUT_FRONT, SIDE_RIGHT] },
    verb: "Pressing",
    products: "soy oil and soymeal",
    waiting: "Waiting for soybeans",
    map_colour: 0xc8a23e,
    compute: 0,
    parts: &OIL_PRESS_PARTS,
};

/// 2×2×4 galvanized Grain Silo (`TOWN-FOOD`): stores up to 1,000 t (100,000 items) of a single crop, flour, bread,
/// feed or straw. Takes belts on three sides and feeds belts leading away from its front auger chute.
pub(super) const GRAIN_SILO_SPEC: ProcessSpec = ProcessSpec {
    block: GRAIN_SILO,
    categories: &[],
    pick: Pick::Bulk,
    buffers: [0, 0, 0],
    side: 0,
    tiers: &[ProcessTier { energy: Energy::Recipe, speed: 1000, fuel: 0, power: 0 }],
    footprint: Footprint { size: [2, 2, 4], ports: &[IN_BACK, IN_LEFT, IN_RIGHT, OUT_FRONT] },
    verb: "Storing",
    products: "grain",
    waiting: "",
    map_colour: 0xb6bec6,
    compute: 0,
    parts: &GRAIN_SILO_PARTS,
};

/// 2×2×2 electric Dairy creamery (`FOOD-DAIRY`): milk in at the back, cheese or butter out front, whey out right.
pub(super) const DAIRY_SPEC: ProcessSpec = ProcessSpec {
    block: DAIRY,
    categories: &[Category::Dairy],
    pick: Pick::Chosen,
    buffers: [1, 0, 1],
    side: 1,
    tiers: &[ProcessTier { energy: Energy::Electric, speed: 1000, fuel: 0, power: 25 }],
    footprint: Footprint { size: [2, 2, 2], ports: &[IN_BACK, OUT_FRONT, SIDE_RIGHT] },
    verb: "Churning",
    products: "cheese, butter and whey",
    waiting: "Pick cheese or butter and feed milk",
    map_colour: 0xf4e4a4,
    compute: 0,
    parts: &DAIRY_PARTS,
};

/// 2×2×2 electric Abattoir (`FOOD-DAIRY`): livestock crates in back, meat out front, hides/bone/blood/tallow right.
pub(super) const ABATTOIR_SPEC: ProcessSpec = ProcessSpec {
    block: ABATTOIR,
    categories: &[Category::Abattoir],
    pick: Pick::ByInput,
    buffers: [1, 0, 1],
    side: 4,
    tiers: &[ProcessTier { energy: Energy::Electric, speed: 1000, fuel: 0, power: 30 }],
    footprint: Footprint { size: [2, 2, 2], ports: &[IN_BACK, OUT_FRONT, SIDE_RIGHT] },
    verb: "Processing",
    products: "meat, hides, bone/blood meal and tallow",
    waiting: "Waiting for livestock crates",
    map_colour: 0xc24a48,
    compute: 0,
    parts: &ABATTOIR_PARTS,
};

/// Timber-and-stone Grain Mill: masonry plinth, twin stacked millstones, overhead timber grain hopper, brass axle,
/// front flour chute, side bran chute, product display on the hopper roof and status lamp.
const MILL_PARTS: [Part; 10] = [
    part([0.0, -0.86, 0.0], [1.76, 0.26, 1.76], Look::Tex([tex::STONE_BRICKS; 3])),
    // Lower bedstone & upper runner millstone.
    round([0.0, -0.44, -0.05], [1.44, 0.36, 1.44], Look::Tex([tex::MILL_STONE; 3])),
    round([0.0, -0.06, -0.05], [1.40, 0.34, 1.40], Look::Tex([tex::MILL_STONE; 3])),
    // Timber frame & overhead grain hopper (top at y = 0.71).
    part([-0.70, -0.10, -0.66], [0.22, 1.32, 0.22], Look::Tex([tex::PLANKS; 3])),
    part([0.70, -0.10, -0.66], [0.22, 1.32, 0.22], Look::Tex([tex::PLANKS; 3])),
    part([0.0, 0.50, -0.05], [1.22, 0.42, 1.22], Look::Tex([tex::PLANKS; 3])),
    round([0.0, 0.24, -0.05], [0.28, 0.52, 0.28], Look::Tex([tex::MAT_BRASS; 3])),
    // Front flour chute & right-side bran chute (clear of port frames at ±0.95).
    part([0.0, -0.48, 0.72], [0.64, 0.38, 0.28], Look::Tex([tex::FLOUR, tex::PLANKS, tex::PLANKS])),
    // Product display standing flush on the hopper roof (y = 0.71 .. 1.15), unobstructed from every side.
    part([0.0, 0.93, -0.05], [0.44, 0.44, 0.44], Look::Product),
    part([0.56, 0.62, 0.58], [0.14, 0.12, 0.12], Look::Lamp),
];

/// Domed brick Bakery oven: masonry hearth, terracotta brick vault, glowing arched oven mouth, chimney vent with smoke,
/// left water-tank cylinder, bread display standing flush on the dome crown and status lamp.
const BAKERY_PARTS: [Part; 10] = [
    part([0.0, -0.86, 0.0], [1.76, 0.26, 1.76], Look::Tex([tex::STONE_BRICKS; 3])),
    part([0.0, -0.22, -0.04], [1.62, 1.02, 1.56], Look::Tex([tex::BAKERY_BRICK; 3])),
    round([0.0, 0.45, -0.04], [1.44, 0.32, 1.44], Look::Tex([tex::BAKERY_BRICK; 3])),
    // Arched cast-iron oven mouth with live glowing fire when baking.
    part([0.0, -0.30, 0.76], [0.88, 0.54, 0.10], Look::Tex([tex::MAT_GUNMETAL; 3])),
    part([0.0, -0.34, 0.82], [0.66, 0.36, 0.04], Look::Fire(tex::SOOT)),
    // Low brick chimney collar (top at y = 0.60, below product display) & rising smoke.
    round([-0.54, 0.44, -0.54], [0.34, 0.32, 0.34], Look::Tex([tex::BAKERY_BRICK; 3])),
    part([-0.54, 0.70, -0.54], [0.55, 0.0, 0.0], Look::Smoke),
    // Left-side dough-water tank (clear of port frames at -0.95).
    round([-0.74, -0.26, -0.34], [0.28, 0.74, 0.28], Look::Tex([tex::STEEL, tex::PIPE_WATER, tex::STEEL])),
    // Product display standing flush on the dome crown (y = 0.61 .. 1.05), clear from all 16 directions.
    part([0.0, 0.83, -0.04], [0.44, 0.44, 0.44], Look::Product),
    part([0.64, 0.36, 0.64], [0.14, 0.12, 0.12], Look::Lamp),
];

/// Steel-and-brass screw Oil Press: heavy steel skid, horizontal ribbed brass screw-press barrel, top bean hopper,
/// electric drive motor, amber oil receiver drum on the front and product display flush on the hopper roof.
const OIL_PRESS_PARTS: [Part; 10] = [
    part([0.0, -0.86, 0.0], [1.76, 0.26, 1.76], Look::Tex([tex::MAT_GUNMETAL; 3])),
    part([0.0, -0.50, -0.08], [1.60, 0.46, 1.34], Look::Tex([tex::STEEL; 3])),
    // Horizontal ribbed brass screw-press barrel.
    round_x([0.0, -0.02, 0.0], [1.50, 0.54, 0.54], Look::Tex([tex::PRESS_BRASS; 3])),
    // Drive motor housing on left end & top bean hopper (top at y = 0.74).
    part([-0.64, 0.02, -0.04], [0.44, 0.62, 0.62], Look::Tex([tex::MOTOR, tex::STEEL, tex::STEEL])),
    part([0.05, 0.50, -0.14], [0.92, 0.48, 0.86], Look::Tex([tex::STEEL; 3])),
    // Front golden soy-oil settling tank (clear of port frames).
    round([0.0, -0.22, 0.60], [0.52, 0.76, 0.52], Look::Tex([tex::STEEL, tex::SOY_OIL, tex::STEEL])),
    // Right-side soymeal cake chute (clear of port frames).
    part([0.74, -0.34, 0.0], [0.24, 0.38, 0.52], Look::Tex([tex::SOYMEAL, tex::STEEL, tex::STEEL])),
    // Brass flywheel cap (top at y = 0.58, below product display).
    round([-0.64, 0.46, -0.04], [0.34, 0.22, 0.34], Look::Tex([tex::MAT_BRASS; 3])),
    // Product display standing flush on the hopper roof (y = 0.74 .. 1.14), clear from all 16 directions.
    part([0.05, 0.94, -0.14], [0.40, 0.40, 0.40], Look::Product),
    part([0.62, 0.34, 0.62], [0.14, 0.12, 0.12], Look::Lamp),
];

/// Tall corrugated galvanized steel Grain Silo (2×2×4): concrete ring foundation, tall cylindrical grain bin,
/// stepped conical zinc roof with brass top vent cap, side steel ladder rails, and front auger discharge chute.
const GRAIN_SILO_PARTS: [Part; 9] = [
    part([0.0, -1.86, 0.0], [1.74, 0.28, 1.74], Look::Tex([tex::CONCRETE; 3])),
    round([0.0, -0.34, 0.0], [1.66, 2.76, 1.66], Look::Tex([tex::GRAIN_SILO_ROOF, tex::GRAIN_SILO_STEEL, tex::FRAME])),
    round([0.0, 1.18, 0.0], [1.72, 0.28, 1.72], Look::Tex([tex::GRAIN_SILO_ROOF; 3])),
    round([0.0, 1.44, 0.0], [1.20, 0.24, 1.20], Look::Tex([tex::GRAIN_SILO_ROOF; 3])),
    round([0.0, 1.68, 0.0], [0.66, 0.24, 0.66], Look::Tex([tex::GRAIN_SILO_ROOF; 3])),
    round([0.0, 1.88, 0.0], [0.28, 0.16, 0.28], Look::Tex([tex::MAT_BRASS; 3])),
    part([0.85, -0.14, 0.24], [0.06, 2.20, 0.06], Look::Tex([tex::MAT_GUNMETAL; 3])),
    part([0.85, -0.14, 0.48], [0.06, 2.20, 0.06], Look::Tex([tex::MAT_GUNMETAL; 3])),
    part([0.0, -1.48, 0.72], [0.56, 0.44, 0.28], Look::Tex([tex::STEEL, tex::MAT_GUNMETAL, tex::FRAME])),
];

/// Gleaming white-enamel & stainless Dairy creamery: tile plinth, twin cylindrical stainless pasteurizer vats,
/// brass lid caps, stainless bridge deck, cheese curd trough, product display on the bridge, and status lamp.
const DAIRY_PARTS: [Part; 10] = [
    part([0.0, -0.86, 0.0], [1.76, 0.26, 1.76], Look::Tex([tex::STONE_BRICKS; 3])),
    part([0.0, -0.52, 0.0], [1.62, 0.42, 1.54], Look::Tex([tex::MILK_CHURN; 3])),
    round([-0.42, 0.02, -0.10], [0.70, 0.88, 0.70], Look::Tex([tex::STEEL, tex::MILK_CHURN, tex::STEEL])),
    round([0.42, 0.02, -0.10], [0.70, 0.88, 0.70], Look::Tex([tex::STEEL, tex::MILK_CHURN, tex::STEEL])),
    round([-0.42, 0.51, -0.10], [0.50, 0.10, 0.50], Look::Tex([tex::MAT_BRASS; 3])),
    round([0.42, 0.51, -0.10], [0.50, 0.10, 0.50], Look::Tex([tex::MAT_BRASS; 3])),
    part([0.0, 0.60, -0.10], [0.92, 0.08, 0.46], Look::Tex([tex::STEEL; 3])),
    part([0.0, -0.02, 0.54], [0.66, 0.54, 0.30], Look::Tex([tex::CHEESE_WHEEL, tex::STEEL, tex::STEEL])),
    part([0.0, 0.85, -0.10], [0.42, 0.42, 0.42], Look::Product),
    part([0.66, 0.36, 0.62], [0.14, 0.12, 0.12], Look::Lamp),
];

/// Cold-chain stainless Abattoir: heavy concrete foundation, white-and-steel hygienic hall with burgundy roof trim,
/// stainless rooftop chiller deck, side co-product chute, product display on the deck, and status lamp.
const ABATTOIR_PARTS: [Part; 9] = [
    part([0.0, -0.86, 0.0], [1.76, 0.26, 1.76], Look::Tex([tex::CONCRETE; 3])),
    part([0.0, -0.18, 0.0], [1.64, 1.10, 1.56], Look::Tex([tex::STEEL, tex::MILK_CHURN, tex::MAT_GUNMETAL])),
    part([0.0, 0.45, 0.0], [1.72, 0.16, 1.64], Look::Tex([tex::MEAT_CUT; 3])),
    part([0.0, 0.61, -0.04], [1.16, 0.16, 1.04], Look::Tex([tex::STEEL; 3])),
    part([-0.64, 0.61, -0.04], [0.12, 0.12, 0.56], Look::Tex([tex::MAT_GUNMETAL; 3])),
    part([0.0, -0.34, 0.81], [0.84, 0.66, 0.06], Look::Tex([tex::MAT_GUNMETAL; 3])),
    part([0.86, -0.34, 0.0], [0.08, 0.42, 0.80], Look::Tex([tex::BONE_MEAL, tex::STEEL, tex::STEEL])),
    part([0.0, 0.90, -0.04], [0.42, 0.42, 0.42], Look::Product),
    part([0.66, 0.45, 0.84], [0.14, 0.12, 0.04], Look::Lamp),
];
