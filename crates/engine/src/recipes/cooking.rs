//! Camp Stove hand recipe and cooking machine recipes (`MEAL-STOVE`, D-073).
//! All stove recipes are unlocked from the start and scale meal portions conservatively by input energy so mixed
//! recipes trade ingredients for carrying density with zero energy duplication (tested in `food/tests.rs`).

use crate::block::{PLANKS, STONE};
use crate::item::{
    BEEF, CHEESE, CHICKEN, EGGS, FISH_FILLET, FLOUR, MIXED_MEAL, MUTTON, OILY_FISH, PACKED_MEAL, PORK, POTATO,
    SOYBEANS, STOVE_ITEM, VEG_PROTEIN, WHITE_FISH,
};

use super::Category::Cooking;
use super::{b, Group, MachineRecipe, Recipe};

pub const STOVE_RECIPE: Recipe = Recipe {
    output: STOVE_ITEM,
    group: Group::Production,
    count: 1,
    inputs: &[(b(STONE), 12), (b(PLANKS), 4)],
    blurb: "A fuelled camp stove (1×1×1) that cooks potatoes, flour, eggs, meat or fish into packed meals. \
            Takes fuel and ingredients by hand or belt and sends cooked meals out the front.",
};

/// Camp Stove machine recipes, appended to `MACHINE_RECIPES` after `FISH_MACHINES` (`COOKING_FIRST = 256`).
/// Single-ingredient recipes produce `PACKED_MEAL`; paired recipes produce `MIXED_MEAL`, including plant-only
/// grain/potato + soy options. `FOOD-RETUNE` (D-076) halved the yields: a potato is 20 minutes of food, not 60.
pub const COOKING_RECIPES: &[MachineRecipe] = &[
    // Row 256 (`COOK_POTATO_ROW`): 1 Potato (7,690 kcal) -> 2 Packed Meals in 10 s.
    MachineRecipe { category: Cooking, inputs: &[(POTATO, 1)], outputs: &[(PACKED_MEAL, 2)], seconds: 10.0 },
    // Row 257: Bread from flour: 1 Flour (35,300 kcal) -> 6 Packed Meals in 14 s.
    MachineRecipe { category: Cooking, inputs: &[(FLOUR, 1)], outputs: &[(PACKED_MEAL, 6)], seconds: 14.0 },
    // Row 258: Cooked eggs: 1 Eggs (13,870 kcal) -> 3 Packed Meals in 10 s.
    MachineRecipe { category: Cooking, inputs: &[(EGGS, 1)], outputs: &[(PACKED_MEAL, 3)], seconds: 10.0 },
    // Row 259–262: Cooked meats (Beef, Mutton, Pork, Chicken).
    MachineRecipe { category: Cooking, inputs: &[(BEEF, 1)], outputs: &[(PACKED_MEAL, 3)], seconds: 10.0 },
    MachineRecipe { category: Cooking, inputs: &[(MUTTON, 1)], outputs: &[(PACKED_MEAL, 3)], seconds: 10.0 },
    MachineRecipe { category: Cooking, inputs: &[(PORK, 1)], outputs: &[(PACKED_MEAL, 3)], seconds: 10.0 },
    MachineRecipe { category: Cooking, inputs: &[(CHICKEN, 1)], outputs: &[(PACKED_MEAL, 2)], seconds: 10.0 },
    // Row 263–265: Single rod catch (White Fish / Oily Fish) or Fish Fillet.
    MachineRecipe { category: Cooking, inputs: &[(WHITE_FISH, 1)], outputs: &[(PACKED_MEAL, 1)], seconds: 8.0 },
    MachineRecipe { category: Cooking, inputs: &[(OILY_FISH, 1)], outputs: &[(PACKED_MEAL, 1)], seconds: 8.0 },
    MachineRecipe { category: Cooking, inputs: &[(FISH_FILLET, 1)], outputs: &[(PACKED_MEAL, 2)], seconds: 10.0 },
    // Row 266–271: Mixed hearty meals (1.5× density per carried slot, trading ingredients for density, no duplication).
    // Plant-only options: Grain/Flour + Soy protein, and Potato + Soybeans.
    MachineRecipe {
        category: Cooking,
        inputs: &[(FLOUR, 1), (VEG_PROTEIN, 1)],
        outputs: &[(MIXED_MEAL, 8)],
        seconds: 16.0,
    },
    MachineRecipe {
        category: Cooking,
        inputs: &[(POTATO, 1), (SOYBEANS, 1)],
        outputs: &[(MIXED_MEAL, 2)],
        seconds: 12.0,
    },
    MachineRecipe { category: Cooking, inputs: &[(POTATO, 1), (EGGS, 1)], outputs: &[(MIXED_MEAL, 3)], seconds: 12.0 },
    MachineRecipe {
        category: Cooking,
        inputs: &[(POTATO, 1), (WHITE_FISH, 1)],
        outputs: &[(MIXED_MEAL, 1)],
        seconds: 10.0,
    },
    MachineRecipe {
        category: Cooking,
        inputs: &[(POTATO, 1), (FISH_FILLET, 1)],
        outputs: &[(MIXED_MEAL, 2)],
        seconds: 12.0,
    },
    MachineRecipe { category: Cooking, inputs: &[(FLOUR, 1), (CHEESE, 1)], outputs: &[(MIXED_MEAL, 5)], seconds: 14.0 },
];
