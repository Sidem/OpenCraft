//! Food processing hand and machine recipes (`FOOD-MILL`):
//! - Hand recipes for the Grain Mill (`MILL_ITEM`), Bakery (`BAKERY_ITEM`), and Oil Press (`OIL_PRESS_ITEM`).
//! - Machine recipes (`FOOD_MACHINES`) matching `docs/specs/farm.md` mass ledger ratios:
//!   - Mill: 4 Wheat/Barley → 3 Flour + 1 Bran (75% / 25%), 4 Rice → 3 Milled Rice + 1 Bran (75% / 25%).
//!   - Bakery: 20 Flour (+ 2 water) → 29 Bread (exact 1.45 kg bread per kg flour).
//!   - Oil Press: 5 Soybeans → 1 Soy Oil + 4 Soymeal (20% oil / 80% high-protein meal).

use crate::block::{GLASS, LOG, PIPE, PLANKS, STONE};
use crate::item::{
    ABATTOIR_ITEM, BAKERY_ITEM, BARLEY, BLOOD_MEAL, BONE_MEAL, BRAN, BREAD, BUTTER, CATTLE_CRATE, CHEESE,
    CHICKEN_CRATE, COPPER_WIRE, DAIRY_ITEM, FARM_DEPOT_ITEM, FLOUR, GEAR, GRAIN_SILO_ITEM, GROW_LIGHT_ITEM,
    HEATER_ITEM, HIDE, IRON_PLATE, IRON_ROD, MEAT, MILK, MILLED_RICE, MILL_ITEM, MOTOR, OIL_PRESS_ITEM,
    PASTURE_GATE_ITEM, PIG_CRATE, POWER_BREAKER_ITEM, RICE, SHEEP_CRATE, SOYBEANS, SOYMEAL, SOY_OIL, SPRINKLER_ITEM,
    TALLOW, WHEAT, WHEY, WOOD_ASH, WOOD_FENCE_ITEM, WOOL,
};

use super::Category::{Abattoir, Baking, Dairy, Milling, Pressing, PressingOil};
use super::{b, Group, MachineRecipe, Recipe};

pub const MILL_RECIPE: Recipe = Recipe {
    output: MILL_ITEM,
    group: Group::Production,
    count: 1,
    inputs: &[(b(STONE), 12), (b(PLANKS), 8), (IRON_PLATE, 6), (IRON_ROD, 4)],
    blurb: "An electric 2×2×2 stone mill (25 kW). Grinds wheat or barley into 75% flour + 25% bran, and mills rice \
            into milled rice + bran. Bran leaves the right-side hatch.",
};

pub const BAKERY_RECIPE: Recipe = Recipe {
    output: BAKERY_ITEM,
    group: Group::Production,
    count: 1,
    inputs: &[(b(STONE), 16), (IRON_PLATE, 6), (IRON_ROD, 4)],
    blurb: "A 2×2×2 brick bread oven. Burns fuel and takes piped water on the left to bake flour into bread \
            (1.45 kg bread per kg flour).",
};

pub const OIL_PRESS_RECIPE: Recipe = Recipe {
    output: OIL_PRESS_ITEM,
    group: Group::Production,
    count: 1,
    inputs: &[(IRON_PLATE, 8), (IRON_ROD, 6), (COPPER_WIRE, 4), (b(STONE), 6)],
    blurb: "An electric 2×2×2 screw press (30 kW). Presses soybeans into 20% soy oil and 80% high-protein soymeal \
            (soymeal leaves the right-side hatch).",
};

pub const GRAIN_SILO_RECIPE: Recipe = Recipe {
    output: GRAIN_SILO_ITEM,
    group: Group::Logistics,
    count: 1,
    inputs: &[(IRON_PLATE, 24), (IRON_ROD, 12), (b(STONE), 16)],
    blurb: "A 2×2×4 galvanized steel grain silo holding up to 1,000 tonnes (100,000 items) of a single crop, flour, \
            bread, feed or straw. Buffers a whole winter of harvests.",
};

pub const FARM_DEPOT_RECIPE: Recipe = Recipe {
    output: FARM_DEPOT_ITEM,
    group: Group::Production,
    count: 1,
    inputs: &[(IRON_PLATE, 20), (GEAR, 8), (MOTOR, 4), (b(PLANKS), 12)],
    blurb: "An electric 2×2×2 farm depot (30 kW while working, 0 kW idle). Dispatches a mobile tractor/combine over \
            the 16×16 field behind it: tills, sows from the left port, and harvests 100% crop out front + straw on \
            the right.",
};

pub const SPRINKLER_RECIPE: Recipe = Recipe {
    output: SPRINKLER_ITEM,
    group: Group::Production,
    count: 1,
    inputs: &[(b(PIPE), 2), (IRON_PLATE, 2), (COPPER_WIRE, 2)],
    blurb: "A 1×1×1 piped rotary sprinkler. Connect any water pipe to irrigate farmland within a 6-block radius \
            toward optimal moisture.",
};

pub const POWER_BREAKER_RECIPE: Recipe = Recipe {
    output: POWER_BREAKER_ITEM,
    group: Group::Power,
    count: 1,
    inputs: &[(IRON_PLATE, 4), (COPPER_WIRE, 4), (IRON_ROD, 2)],
    blurb: "A 1×1×1 controllable power switchgear pole. Wire it between a main grid and a sub-grid to cut or restore \
            power via sensors, timers, logic gates, signal channels or manual toggle.",
};

pub const GROW_LIGHT_RECIPE: Recipe = Recipe {
    output: GROW_LIGHT_ITEM,
    group: Group::Production,
    count: 1,
    inputs: &[(IRON_PLATE, 2), (COPPER_WIRE, 4), (b(GLASS), 2)],
    blurb: "A 10 kW full-spectrum horticultural LED bar. Lights shaded or indoor crops within 6 blocks to full \
            daylight; pair with clock & light sensors to run only when needed.",
};

pub const WOOD_ASH_RECIPE: Recipe = Recipe {
    output: WOOD_ASH,
    group: Group::Materials,
    count: 2,
    inputs: &[(b(LOG), 2)],
    blurb: "Potash-rich wood ash burned from logs (K₂O + trace P₂O₅). Right-click farmland or load into a Farm Depot \
            to replenish soil potassium and phosphate.",
};

pub const HEATER_RECIPE: Recipe = Recipe {
    output: HEATER_ITEM,
    group: Group::Production,
    count: 1,
    inputs: &[(IRON_PLATE, 4), (COPPER_WIRE, 4), (IRON_ROD, 2)],
    blurb:
        "A 15 kW electric greenhouse convector heater. Warms enclosed glass greenhouses by +18°C within 6 blocks for \
            winter growing; pair with a Temperature Sensor to automate.",
};

pub const PASTURE_GATE_RECIPE: Recipe = Recipe {
    output: PASTURE_GATE_ITEM,
    group: Group::Production,
    count: 1,
    inputs: &[(b(PLANKS), 8), (b(LOG), 4), (IRON_PLATE, 4)],
    blurb: "Anchors a fenced livestock grazing pasture. Takes starter livestock crates and grain/hay feed in, grazes \
            enclosed grass blocks, and outputs milk, eggs, wool, surplus crates, and manure (right port).",
};

pub const WOOD_FENCE_RECIPE: Recipe = Recipe {
    output: WOOD_FENCE_ITEM,
    group: Group::Building,
    count: 4,
    inputs: &[(b(PLANKS), 2), (b(LOG), 1)],
    blurb: "Split-rail timber pasture fence. Enclose open grass around a Pasture Gate to build a grazing paddock.",
};

pub const DAIRY_RECIPE: Recipe = Recipe {
    output: DAIRY_ITEM,
    group: Group::Production,
    count: 1,
    inputs: &[(IRON_PLATE, 12), (COPPER_WIRE, 6), (b(GLASS), 4), (b(STONE), 8)],
    blurb: "An electric 2×2×2 stainless dairy creamery (25 kW). Churns raw milk into aged cheese or butter out front, \
            plus liquid whey (livestock feed) out the right hatch.",
};

pub const ABATTOIR_RECIPE: Recipe = Recipe {
    output: ABATTOIR_ITEM,
    group: Group::Production,
    count: 1,
    inputs: &[(IRON_PLATE, 14), (IRON_ROD, 8), (GEAR, 4), (b(STONE), 10)],
    blurb: "An electric 2×2×2 cold-chain abattoir (30 kW). Dresses livestock crates into meat out front, plus hides, \
            bone meal (P), blood meal (N), and tallow fuel out the right hatch.",
};

/// Food processing & soil fertiliser machine recipes appended after `REFIT_POWER_BELT` (rows 243–248).
pub const FOOD_MACHINES: &[MachineRecipe] = &[
    // Row 243: 4 Wheat (40 kg) → 3 Flour (30 kg, 75%) + 1 Bran (10 kg, 25%)
    MachineRecipe { category: Milling, inputs: &[(WHEAT, 4)], outputs: &[(FLOUR, 3), (BRAN, 1)], seconds: 4.0 },
    // Row 244: 4 Barley (40 kg) → 3 Flour (30 kg, 75%) + 1 Bran (10 kg, 25%)
    MachineRecipe { category: Milling, inputs: &[(BARLEY, 4)], outputs: &[(FLOUR, 3), (BRAN, 1)], seconds: 4.0 },
    // Row 245: 4 Rice (40 kg) → 3 Milled Rice (30 kg, 75%) + 1 Bran (10 kg, 25%)
    MachineRecipe { category: Milling, inputs: &[(RICE, 4)], outputs: &[(MILLED_RICE, 3), (BRAN, 1)], seconds: 4.0 },
    // Row 246 (`BAKE_BREAD_ROW`): 20 Flour (200 kg) + 2 water → 29 Bread (290 kg = 1.45× flour)
    MachineRecipe { category: Baking, inputs: &[(FLOUR, 20)], outputs: &[(BREAD, 29)], seconds: 10.0 },
    // Row 247: 5 Soybeans (50 kg) → 1 Soy Oil (10 kg, 20%) + 4 Soymeal (40 kg, 80%)
    MachineRecipe {
        category: PressingOil,
        inputs: &[(SOYBEANS, 5)],
        outputs: &[(SOY_OIL, 1), (SOYMEAL, 4)],
        seconds: 5.0,
    },
    // Row 248: 2 Log → 2 Wood Ash (potash fertiliser from Forester timber in a Constructor).
    MachineRecipe { category: Pressing, inputs: &[(b(LOG), 2)], outputs: &[(WOOD_ASH, 2)], seconds: 3.0 },
    // Row 249 (FOOD-DAIRY): 10 Milk → 1 Cheese (10%) + 3 Whey (pig/cattle feed).
    MachineRecipe { category: Dairy, inputs: &[(MILK, 10)], outputs: &[(CHEESE, 1), (WHEY, 3)], seconds: 6.0 },
    // Row 250 (FOOD-DAIRY): 10 Milk → 1 Butter + 2 Whey.
    MachineRecipe { category: Dairy, inputs: &[(MILK, 10)], outputs: &[(BUTTER, 1), (WHEY, 2)], seconds: 5.0 },
    // Row 251 (FOOD-DAIRY): 1 Cattle Crate → 10 Meat + 2 Hide + 2 Bone Meal (P) + 2 Blood Meal (N).
    MachineRecipe {
        category: Abattoir,
        inputs: &[(CATTLE_CRATE, 1)],
        outputs: &[(MEAT, 10), (HIDE, 2), (BONE_MEAL, 2), (BLOOD_MEAL, 2)],
        seconds: 8.0,
    },
    // Row 252 (FOOD-DAIRY): 1 Sheep Crate → 2 Meat + 1 Hide + 1 Bone Meal (P) + 1 Wool.
    MachineRecipe {
        category: Abattoir,
        inputs: &[(SHEEP_CRATE, 1)],
        outputs: &[(MEAT, 2), (HIDE, 1), (BONE_MEAL, 1), (WOOL, 1)],
        seconds: 5.0,
    },
    // Row 253 (FOOD-DAIRY): 1 Pig Crate → 4 Meat + 1 Tallow (fuel) + 1 Bone Meal (P) + 1 Blood Meal (N).
    MachineRecipe {
        category: Abattoir,
        inputs: &[(PIG_CRATE, 1)],
        outputs: &[(MEAT, 4), (TALLOW, 1), (BONE_MEAL, 1), (BLOOD_MEAL, 1)],
        seconds: 6.0,
    },
    // Row 254 (FOOD-DAIRY): 1 Chicken Crate → 1 Meat + 1 Bone Meal (P) + 1 Blood Meal (N).
    MachineRecipe {
        category: Abattoir,
        inputs: &[(CHICKEN_CRATE, 1)],
        outputs: &[(MEAT, 1), (BONE_MEAL, 1), (BLOOD_MEAL, 1)],
        seconds: 3.0,
    },
];
