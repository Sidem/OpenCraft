//! The food processors (`FOOD-SYM`, `docs/specs/archive/food.md` section 2) and the Grain Silo. One shape for each source:
//! the raw good in at the back, its Carbs, Fat and Protein products out the front, what goes back to the farm out the
//! right side (the recipe's last output, `food::SORTING`):
//! - `MILL_SPEC` (`block::MILL`, 25 kW): any crop into Flour, Vegetable Oil, Vegetable Protein and Bran.
//! - `DAIRY_SPEC` (`block::DAIRY`, 25 kW): Milk into Cheese, Butter and Whey.
//! - `ABATTOIR_SPEC` (`block::ABATTOIR`, 30 kW): any livestock crate into its meat, Animal Fat and Bone Meal.
//! - `FISH_HOUSE_SPEC` (`block::FISH_HOUSE`, 25 kW): any whole fish into Fish Fillet, Fish Oil and Fishmeal.

use crate::block::{tex, ABATTOIR, DAIRY, FISH_HOUSE, GRAIN_SILO, MILL};
use crate::recipes::Category;

use super::super::footprint::{Footprint, Port, Role, Side, Which};
use super::instruments::Drive;
use super::model::{leaned, part, round, tapered, Look, Part};
use super::specs::{Energy, Pick, ProcessSpec, ProcessTier};

const IN_BACK: Port = Port { side: Side::Back, role: Role::In, cell: Which::All };
const IN_LEFT: Port = Port { side: Side::Left, role: Role::In, cell: Which::All };
const IN_RIGHT: Port = Port { side: Side::Right, role: Role::In, cell: Which::All };
const OUT_FRONT: Port = Port { side: Side::Front, role: Role::Out, cell: Which::All };
const SIDE_RIGHT: Port = Port { side: Side::Right, role: Role::Side, cell: Which::All };

/// 2×2×2 electric Mill: any crop in at the back, flour, oil and protein out the front, bran out the right side.
pub(super) const MILL_SPEC: ProcessSpec = ProcessSpec {
    block: MILL,
    categories: &[Category::Milling],
    pick: Pick::ByInput,
    // An input slot for each crop, so a part batch of one never blocks the others on a mixed belt.
    buffers: [crate::farm::crops::CROP_COUNT, 0, 3],
    side: 1,
    tiers: &[ProcessTier { energy: Energy::Electric, speed: 1000, fuel: 0, power: 25 }],
    footprint: Footprint { size: [2, 2, 2], ports: &[IN_BACK, OUT_FRONT, SIDE_RIGHT] },
    verb: "Milling",
    products: "flour, vegetable oil, vegetable protein and bran",
    waiting: "Waiting for wheat, soybeans or potatoes",
    map_colour: 0xc9b48a,
    compute: 0,
    parts: &MILL_PARTS,
};

/// 2×2×4 galvanized Grain Silo (`TOWN-FOOD`): stores up to 1,000 t (100,000 items) of a single crop, flour, feed or
/// straw. Takes belts on three sides and feeds belts leading away from its front auger chute.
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

/// 2×2×2 electric Dairy creamery: milk in at the back, cheese and butter out the front, whey out the right side.
pub(super) const DAIRY_SPEC: ProcessSpec = ProcessSpec {
    block: DAIRY,
    categories: &[Category::Dairy],
    pick: Pick::ByInput,
    buffers: [1, 0, 2],
    side: 1,
    tiers: &[ProcessTier { energy: Energy::Electric, speed: 1000, fuel: 0, power: 25 }],
    footprint: Footprint { size: [2, 2, 2], ports: &[IN_BACK, OUT_FRONT, SIDE_RIGHT] },
    verb: "Churning",
    products: "cheese, butter and whey",
    waiting: "Waiting for milk",
    map_colour: 0xf4e4a4,
    compute: 0,
    parts: &DAIRY_PARTS,
};

/// 2×2×2 electric Abattoir: any livestock crate in at the back, its meat and animal fat out the front, bone meal out
/// the right side.
pub(super) const ABATTOIR_SPEC: ProcessSpec = ProcessSpec {
    block: ABATTOIR,
    categories: &[Category::Abattoir],
    pick: Pick::ByInput,
    // An input slot for each animal, and an output slot for each meat and the fat, so a mixed herd never blocks it.
    buffers: [crate::stock::species::SPECIES_COUNT, 0, 5],
    side: 1,
    tiers: &[ProcessTier { energy: Energy::Electric, speed: 1000, fuel: 0, power: 30 }],
    footprint: Footprint { size: [2, 2, 2], ports: &[IN_BACK, OUT_FRONT, SIDE_RIGHT] },
    verb: "Processing",
    products: "meat, animal fat and bone meal",
    waiting: "Waiting for livestock crates",
    map_colour: 0xc24a48,
    compute: 0,
    parts: &ABATTOIR_PARTS,
};

/// 2×2×2 electric Fish House: any whole fish in at the back, fillets and fish oil out the front, fishmeal out the right
/// side.
pub(super) const FISH_HOUSE_SPEC: ProcessSpec = ProcessSpec {
    block: FISH_HOUSE,
    categories: &[Category::Filleting],
    pick: Pick::ByInput,
    // An input slot for each fish, so a part batch of one never blocks the other on a mixed belt.
    buffers: [crate::fish::rod::CAUGHT.len(), 0, 2],
    side: 1,
    tiers: &[ProcessTier { energy: Energy::Electric, speed: 1000, fuel: 0, power: 25 }],
    footprint: Footprint { size: [2, 2, 2], ports: &[IN_BACK, OUT_FRONT, SIDE_RIGHT] },
    verb: "Filleting",
    products: "fish fillet, fish oil and fishmeal",
    waiting: "Waiting for whole fish",
    map_colour: 0x6fa8c4,
    compute: 0,
    parts: &FISH_HOUSE_PARTS,
};

/// Timber-and-stone Mill: masonry plinth, twin stacked millstones, overhead timber grain hopper, brass axle,
/// front flour chute, side bran chute, product display on the hopper roof and status lamp.
const MILL_PARTS: [Part; 10] = [
    part([0.0, -0.86, 0.0], [1.76, 0.26, 1.76], Look::Tex([tex::STONE_BRICKS; 3])),
    // Lower bedstone & upper runner millstone.
    round([0.0, -0.494, -0.05], [1.44, 0.472, 1.44], Look::Tex([tex::MILL_STONE; 3])),
    part([0.0, -0.06, -0.05], [0.0; 3], Look::Instrument(Drive::Runner)),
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

/// Tall corrugated galvanized steel Grain Silo (2×2×4): concrete ring foundation, tall cylindrical grain bin,
/// stepped conical zinc roof with brass top vent cap, side steel ladder rails, and front auger discharge chute.
const GRAIN_SILO_PARTS: [Part; 6] = [
    part([0.0, -1.86, 0.0], [1.74, 0.28, 1.74], Look::Tex([tex::CONCRETE; 3])),
    round([0.0, -0.34, 0.0], [1.66, 2.76, 1.66], Look::Tex([tex::GRAIN_SILO_ROOF, tex::GRAIN_SILO_STEEL, tex::FRAME])),
    tapered([0.0, 1.42, 0.0], [1.75, 0.76, 1.75], Look::Tex([tex::GRAIN_SILO_ROOF; 3]), 0.19),
    round([0.0, 1.88, 0.0], [0.32, 0.16, 0.32], Look::Tex([tex::MAT_BRASS; 3])),
    part([0.0, 0.0, 0.84], [0.32, 2.1, 0.04], Look::Tex([tex::LADDER; 3])),
    part([0.0, -1.48, 0.72], [0.56, 0.44, 0.28], Look::Tex([tex::STEEL, tex::MAT_GUNMETAL, tex::FRAME])),
];

/// Gleaming white-enamel & stainless Dairy creamery: tile plinth, twin cylindrical stainless pasteurizer vats,
/// brass lid caps, stainless bridge deck, cheese curd trough, product display on the bridge, and status lamp.
const DAIRY_PARTS: [Part; 13] = [
    part([0.0, -0.86, 0.0], [1.76, 0.26, 1.76], Look::Tex([tex::STONE_BRICKS; 3])),
    part([0.0, -0.52, 0.0], [1.62, 0.42, 1.54], Look::Tex([tex::MILK_CHURN; 3])),
    round([-0.42, 0.02, -0.10], [0.70, 0.88, 0.70], Look::Tex([tex::STEEL, tex::MILK_CHURN, tex::STEEL])),
    round([0.42, 0.02, -0.10], [0.70, 0.88, 0.70], Look::Tex([tex::STEEL, tex::MILK_CHURN, tex::STEEL])),
    round([-0.42, 0.51, -0.10], [0.50, 0.10, 0.50], Look::Tex([tex::MAT_BRASS; 3])),
    round([0.42, 0.51, -0.10], [0.50, 0.10, 0.50], Look::Tex([tex::MAT_BRASS; 3])),
    part([0.0, 0.60, -0.10], [0.92, 0.08, 0.46], Look::Tex([tex::STEEL; 3])),
    part([0.0, -0.045, 0.54], [0.66, 0.54, 0.30], Look::Tex([tex::CHEESE_WHEEL, tex::STEEL, tex::STEEL])),
    part([0.0, 0.85, -0.10], [0.42, 0.42, 0.42], Look::Product),
    part([0.27, 0.19, 0.71], [0.14, 0.12, 0.12], Look::Lamp),
    round([-0.42, 0.22, -0.10], [0.74, 0.075, 0.74], Look::Tex([tex::MAT_AETHER; 3])),
    round([0.42, 0.22, -0.10], [0.74, 0.075, 0.74], Look::Tex([tex::MAT_AETHER; 3])),
    part([0.0, 0.25, 0.54], [0.0; 3], Look::Instrument(Drive::Agitator)),
];

/// Cold-chain stainless Abattoir: heavy concrete foundation, white-and-steel hygienic hall with burgundy roof trim,
/// stainless rooftop chiller deck, side co-product chute, product display on the deck, and status lamp.
const ABATTOIR_PARTS: [Part; 13] = [
    part([0.0, -0.86, 0.0], [1.76, 0.26, 1.76], Look::Tex([tex::CONCRETE; 3])),
    part([0.0, -0.18, 0.0], [1.64, 1.10, 1.56], Look::Tex([tex::STEEL, tex::MILK_CHURN, tex::MAT_GUNMETAL])),
    part([0.0, 0.45, 0.0], [1.72, 0.16, 1.64], Look::Tex([tex::GRID_FIRST + 1; 3])),
    part([0.0, 0.61, -0.04], [1.16, 0.16, 1.04], Look::Tex([tex::STEEL; 3])),
    part([-0.64, 0.61, -0.04], [0.12, 0.12, 0.56], Look::Tex([tex::MAT_GUNMETAL; 3])),
    part([0.0, -0.34, 0.81], [0.84, 0.66, 0.06], Look::Tex([tex::FRAME, tex::TOWER_SIDE, tex::FRAME])),
    part([0.86, -0.34, 0.0], [0.08, 0.42, 0.80], Look::Tex([tex::BONE_MEAL, tex::STEEL, tex::STEEL])),
    part([0.0, 0.90, -0.04], [0.42, 0.42, 0.42], Look::Product),
    part([0.66, 0.45, 0.84], [0.14, 0.12, 0.04], Look::Lamp),
    part([-0.57, 0.04, 0.79], [0.32, 0.20, 0.065], Look::Tex([tex::CAB_GLASS; 3])),
    part([0.57, 0.04, 0.79], [0.32, 0.20, 0.065], Look::Tex([tex::CAB_GLASS; 3])),
    round([0.59, 0.565, 0.48], [0.47, 0.08, 0.47], Look::Tex([tex::FRAME; 3])),
    part([0.59, 0.63, 0.48], [0.0; 3], Look::Instrument(Drive::Fan(0.39))),
];

/// Harbour-shed Fish House, kin to the Fishing Platform's hut: stone quay plinth, timber hall with a white enamel
/// band, pitched zinc roof, brass-capped oil kettle at the left, filleting trough in front, side fishmeal chute,
/// product display on the ridge vent, and status lamp.
const FISH_HOUSE_PARTS: [Part; 15] = [
    part([0.0, -0.86, 0.0], [1.76, 0.26, 1.76], Look::Tex([tex::STONE_BRICKS; 3])),
    part([0.16, -0.36, -0.06], [1.28, 0.76, 1.30], Look::Tex([tex::PLANKS; 3])),
    part([0.16, 0.10, -0.06], [1.34, 0.18, 1.36], Look::Tex([tex::MILK_CHURN; 3])),
    // The pitched roof over its gable, the ridge across.
    part([0.16, 0.28, -0.06], [1.22, 0.20, 0.66], Look::Tex([tex::PLANKS; 3])),
    leaned([0.16, 0.36, 0.30], [1.46, 0.08, 0.88], Look::Tex([tex::GRAIN_SILO_ROOF; 3]), 0.0, 0.42),
    leaned([0.16, 0.36, -0.42], [1.46, 0.08, 0.88], Look::Tex([tex::GRAIN_SILO_ROOF; 3]), 0.0, -0.42),
    // The oil kettle and its cap.
    round([-0.66, -0.22, -0.30], [0.42, 1.06, 0.42], Look::Tex([tex::STEEL; 3])),
    round([-0.66, 0.36, -0.30], [0.30, 0.12, 0.30], Look::Tex([tex::MAT_BRASS; 3])),
    part([0.16, -0.50, 0.72], [0.84, 0.36, 0.26], Look::Tex([tex::FISH_FILLET, tex::STEEL, tex::STEEL])),
    part([0.84, -0.44, 0.0], [0.10, 0.40, 0.72], Look::Tex([tex::FISHMEAL, tex::STEEL, tex::STEEL])),
    part([0.16, 0.58, -0.06], [0.56, 0.14, 0.36], Look::Tex([tex::STEEL; 3])),
    part([0.16, 0.86, -0.06], [0.42, 0.42, 0.42], Look::Product),
    part([0.62, -0.10, 0.63], [0.14, 0.12, 0.10], Look::Lamp),
    part([0.06, -0.145, 0.61], [0.62, 0.22, 0.07], Look::Tex([tex::CAB_GLASS; 3])),
    part([0.06, -0.14, 0.65], [0.05, 0.25, 0.05], Look::Tex([tex::MAT_BRASS; 3])),
];
