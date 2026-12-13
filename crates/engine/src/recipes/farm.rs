//! Farm machines' hand recipes and the food processors' machine recipes (`FOOD-SYM`, `docs/specs/archive/food.md` section 2).
//! One shape for every source: each processor takes any raw good of its source and splits it by its real make-up into
//! up to four slots, Carbs, Fat and Protein out the front and what goes back to the farm out the side (always the
//! last output; `food::SORTING`, lint in `food/tests.rs`):
//! - Mill, any crop: 4 Wheat → 3 Flour + 1 Bran; 5 Soybeans → 3 Vegetable Protein + 1 Vegetable Oil + 1 Bran;
//!   10 Potatoes → 2 Flour + 1 Bran (peel).
//! - Dairy: 20 Milk → 2 Cheese (skim-milk: the cream went to butter) + 1 Butter + 6 Whey.
//! - Abattoir, any livestock crate: its own meat, Animal Fat and Bone Meal.
//! - Fish House, any whole fish: Fish Fillet, Fish Oil and Fishmeal (`FISH_MACHINES`).

use crate::block::{GLASS, LOG, PIPE, PLANKS, STONE};
use crate::item::{
    ABATTOIR_ITEM, ANIMAL_FAT, BEEF, BONE_MEAL, BRAN, BUTTER, CATTLE_CRATE, CHEESE, CHICKEN, CHICKEN_CRATE,
    COPPER_WIRE, DAIRY_ITEM, FARM_DEPOT_ITEM, FISHING_PLATFORM_ITEM, FISHMEAL, FISH_FILLET, FISH_HOUSE_ITEM, FISH_OIL,
    FLOUR, GEAR, GRAIN_SILO_ITEM, GROW_LIGHT_ITEM, HEATER_ITEM, IRON_PLATE, IRON_ROD, MILK, MILL_ITEM, MOTOR, MUTTON,
    OILY_FISH, PASTURE_GATE_ITEM, PIG_CRATE, PORK, POTATO, POWER_BREAKER_ITEM, ROPE_ITEM, SHEEP_CRATE, SOYBEANS,
    SPRINKLER_ITEM, VEG_OIL, VEG_PROTEIN, WHEAT, WHEY, WHITE_FISH, WOOD_ASH, WOOD_FENCE_ITEM,
};

use super::Category::{Abattoir, Dairy, Filleting, Milling, Pressing};
use super::{b, Group, MachineRecipe, Recipe};

pub const MILL_RECIPE: Recipe = Recipe {
    output: MILL_ITEM,
    group: Group::Production,
    count: 1,
    inputs: &[(b(STONE), 12), (b(PLANKS), 8), (IRON_PLATE, 6), (IRON_ROD, 4)],
    blurb: "An electric 2×2×2 stone mill (25 kW). Splits any crop into flour, vegetable oil and vegetable protein out \
            the front, and bran (feed) out the right side.",
};

pub const GRAIN_SILO_RECIPE: Recipe = Recipe {
    output: GRAIN_SILO_ITEM,
    group: Group::Logistics,
    count: 1,
    inputs: &[(IRON_PLATE, 24), (IRON_ROD, 12), (b(STONE), 16)],
    blurb: "A 2×2×4 galvanized steel grain silo holding up to 1,000 tonnes (100,000 items) of a single crop, flour, \
            feed or straw. Buffers a whole winter of harvests.",
};

pub const FARM_DEPOT_RECIPE: Recipe = Recipe {
    output: FARM_DEPOT_ITEM,
    group: Group::Production,
    count: 1,
    inputs: &[(IRON_PLATE, 20), (GEAR, 8), (MOTOR, 4), (b(PLANKS), 12)],
    blurb: "An electric 2×2×2 farm depot (30 kW while working, 0 kW idle). Dispatches a mobile tractor/combine over \
            the 16×16 field behind it: tills as far as seeds allow, keeps seed to replant, and sends surplus out front + straw on \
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
            enclosed grass blocks, and outputs milk, eggs, wool, surplus pairs and manure together. Filter the output belt.",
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
    blurb: "An electric 2×2×2 stainless dairy creamery (25 kW). Splits milk into cheese and butter out the front, and \
            whey (feed) out the right side.",
};

pub const ABATTOIR_RECIPE: Recipe = Recipe {
    output: ABATTOIR_ITEM,
    group: Group::Production,
    count: 1,
    inputs: &[(IRON_PLATE, 14), (IRON_ROD, 8), (GEAR, 4), (b(STONE), 10)],
    blurb: "An electric 2×2×2 cold-chain abattoir (30 kW). Splits any livestock crate into its meat and animal fat \
            out the front, and bone meal (fertiliser) out the right side.",
};

pub const FISH_HOUSE_RECIPE: Recipe = Recipe {
    output: FISH_HOUSE_ITEM,
    group: Group::Production,
    count: 1,
    inputs: &[(b(PLANKS), 12), (IRON_PLATE, 12), (COPPER_WIRE, 6), (b(STONE), 8)],
    blurb: "An electric 2×2×2 fish house (25 kW). Splits any whole fish into fillet and fish oil out the front, and \
            fishmeal (fertiliser) out the right side.",
};

pub const FISHING_PLATFORM_RECIPE: Recipe = Recipe {
    output: FISHING_PLATFORM_ITEM,
    group: Group::Production,
    count: 1,
    inputs: &[(b(LOG), 12), (b(PLANKS), 16), (ROPE_ITEM, 4), (IRON_PLATE, 8), (COPPER_WIRE, 6)],
    blurb:
        "A net hut on pilings (15 kW). Place it on the sea over a fishing ground: it nets whole fish out the front, \
            and rests when the ground is down to half, so the fish never run out.",
};

/// The food processors' and wood ash's machine recipes, after `REFIT_POWER_BELT` (rows 243–251, `rows.rs`).
pub const FOOD_MACHINES: &[MachineRecipe] = &[
    // Mill, any crop. Row 243: 40 kg wheat → 30 kg flour (75%) + 10 kg bran.
    MachineRecipe { category: Milling, inputs: &[(WHEAT, 4)], outputs: &[(FLOUR, 3), (BRAN, 1)], seconds: 4.0 },
    // Row 244: 50 kg soybeans → 30 kg protein concentrate, 10 kg oil (18% real), 10 kg hulls.
    MachineRecipe {
        category: Milling,
        inputs: &[(SOYBEANS, 5)],
        outputs: &[(VEG_PROTEIN, 3), (VEG_OIL, 1), (BRAN, 1)],
        seconds: 5.0,
    },
    // Row 245: 100 kg potatoes (80% water) → 20 kg potato flour + 10 kg peel.
    MachineRecipe { category: Milling, inputs: &[(POTATO, 10)], outputs: &[(FLOUR, 2), (BRAN, 1)], seconds: 5.0 },
    // Row 246: 2 Log → 2 Wood Ash (potash fertiliser from Forester timber in a Constructor).
    MachineRecipe { category: Pressing, inputs: &[(b(LOG), 2)], outputs: &[(WOOD_ASH, 2)], seconds: 3.0 },
    // Dairy. Row 247: 200 kg milk → 20 kg skim-milk cheese, 10 kg butter (its cream), 60 kg whey.
    MachineRecipe {
        category: Dairy,
        inputs: &[(MILK, 20)],
        outputs: &[(CHEESE, 2), (BUTTER, 1), (WHEY, 6)],
        seconds: 8.0,
    },
    // Abattoir, any animal: its own meat, Animal Fat, Bone Meal. Rows 248–251: cattle, sheep, pig, chicken.
    // A crate is a pair; meat in 10 kg items near a real carcass (D-068): cattle 2 x 280 kg, sheep 2 x 25, pigs 2 x 80.
    MachineRecipe {
        category: Abattoir,
        inputs: &[(CATTLE_CRATE, 1)],
        outputs: &[(BEEF, 56), (ANIMAL_FAT, 8), (BONE_MEAL, 6)],
        seconds: 8.0,
    },
    MachineRecipe {
        category: Abattoir,
        inputs: &[(SHEEP_CRATE, 1)],
        outputs: &[(MUTTON, 5), (ANIMAL_FAT, 1), (BONE_MEAL, 1)],
        seconds: 5.0,
    },
    MachineRecipe {
        category: Abattoir,
        inputs: &[(PIG_CRATE, 1)],
        outputs: &[(PORK, 16), (ANIMAL_FAT, 6), (BONE_MEAL, 2)],
        seconds: 6.0,
    },
    MachineRecipe {
        category: Abattoir,
        inputs: &[(CHICKEN_CRATE, 1)],
        outputs: &[(CHICKEN, 1), (BONE_MEAL, 1)],
        seconds: 3.0,
    },
];

/// The Fish House's machine recipes, after `CELLS` (rows 254 and 255, `rows.rs`). Fillet is 40% of a white fish and
/// 50% of an oily one, and 22.5% of what is left dries to meal (`docs/specs/fish.md` ledger). Cod gives its liver oil;
/// herring the 9% fat its lean fillets leave behind. Each is the nearest whole crate (oil: 5 kg cans), which a batch
/// of at most a stack of fish allows (lint in `food/tests.rs`).
pub const FISH_MACHINES: &[MachineRecipe] = &[
    // 150 kg of cod → 60 kg fillet + 5 kg oil + 20 kg meal.
    MachineRecipe {
        category: Filleting,
        inputs: &[(WHITE_FISH, 50)],
        outputs: &[(FISH_FILLET, 6), (FISH_OIL, 1), (FISHMEAL, 2)],
        seconds: 8.0,
    },
    // 60 kg of herring → 30 kg fillet + 5 kg oil + 10 kg meal.
    MachineRecipe {
        category: Filleting,
        inputs: &[(OILY_FISH, 60)],
        outputs: &[(FISH_FILLET, 3), (FISH_OIL, 1), (FISHMEAL, 1)],
        seconds: 5.0,
    },
];
