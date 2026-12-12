//! The machine rows of Chemistry and Compute (Milestones 10 and 11), from barrels to AI accelerators: the second
//! table `MACHINE_RECIPES` (`machine.rs`) joins, straight after the main one, so their indices are unchanged.
//! Saved machines hold row indices: never reorder; new rows go in the last table `MACHINE_RECIPES` joins. `CELLS`, the
//! acid battery, is one such later table.

use crate::block::*;
use crate::item::*;

use super::b;
use super::Category::{Assembly, Blasting, Chemistry, Cracking, Distilling, Electrolysis, Enrichment, Fabrication};
use super::Category::{Crushing, Pressing, Smelting, Splitting, Washing};
use super::MachineRecipe;

pub(super) const LATER: &[MachineRecipe] = &[
    MachineRecipe { category: Pressing, inputs: &[(STEEL_PLATE, 1)], outputs: &[(EMPTY_BARREL, 2)], seconds: 1.5 },
    // Distil and Crack pour a barrel's oil into another, so the shells go through: 3 in, 3 out, and 2 in, 2 out.
    MachineRecipe {
        category: Distilling,
        inputs: &[(CRUDE_BARREL, 3)],
        outputs: &[(NAPHTHA_BARREL, 1), (DIESEL_BARREL, 1), (HEAVY_OIL_BARREL, 1), (SULFUR, 1)],
        seconds: 6.0,
    },
    MachineRecipe {
        category: Cracking,
        inputs: &[(HEAVY_OIL_BARREL, 2)],
        outputs: &[(NAPHTHA_BARREL, 1), (DIESEL_BARREL, 1)],
        seconds: 4.0,
    },
    // The chemical plant: plastic gives its two naphtha barrels' shells back (byproduct), acid and lubricant fill one.
    MachineRecipe {
        category: Chemistry,
        inputs: &[(NAPHTHA_BARREL, 2), (b(COAL_ORE), 1)],
        outputs: &[(PLASTIC, 4), (EMPTY_BARREL, 2)],
        seconds: 4.0,
    },
    MachineRecipe {
        category: Chemistry,
        inputs: &[(SULFUR, 1), (EMPTY_BARREL, 1)],
        outputs: &[(ACID_BARREL, 1)],
        seconds: 3.0,
    },
    MachineRecipe {
        category: Chemistry,
        inputs: &[(HEAVY_OIL_BARREL, 1), (EMPTY_BARREL, 1)],
        outputs: &[(LUBRICANT_BARREL, 2)],
        seconds: 3.0,
    },
    // The electrolyser splits two units of water into three barrels of gas (three empties in, three out).
    MachineRecipe {
        category: Splitting,
        inputs: &[(EMPTY_BARREL, 3)],
        outputs: &[(HYDROGEN_BARREL, 2), (OXYGEN_BARREL, 1)],
        seconds: 6.0,
    },
    // The washer takes only crushed ore: 3 crushed + 1 water → 4 washed + 1 tailings (the crusher stays the first step).
    MachineRecipe {
        category: Washing,
        inputs: &[(CRUSHED_IRON, 3)],
        outputs: &[(WASHED_IRON, 4), (b(TAILINGS), 1)],
        seconds: 3.0,
    },
    MachineRecipe {
        category: Washing,
        inputs: &[(CRUSHED_COPPER, 3)],
        outputs: &[(WASHED_COPPER, 4), (b(TAILINGS), 1)],
        seconds: 3.0,
    },
    MachineRecipe {
        category: Washing,
        inputs: &[(CRUSHED_BAUXITE, 3)],
        outputs: &[(WASHED_BAUXITE, 4), (b(TAILINGS), 1)],
        seconds: 3.0,
    },
    MachineRecipe { category: Smelting, inputs: &[(WASHED_IRON, 1)], outputs: &[(IRON_INGOT, 1)], seconds: 1.5 },
    MachineRecipe { category: Smelting, inputs: &[(WASHED_COPPER, 1)], outputs: &[(COPPER_INGOT, 1)], seconds: 1.5 },
    // The same 15 a pair as crushed bauxite, so washing saves a quarter of the ore (3.75 ore an ingot).
    MachineRecipe {
        category: Electrolysis,
        inputs: &[(WASHED_BAUXITE, 15), (QUICKLIME, 2)],
        outputs: &[(ALUMINIUM_INGOT, 2), (b(SLAG), 2)],
        seconds: 12.0,
    },
    MachineRecipe { category: Crushing, inputs: &[(b(TAILINGS), 1)], outputs: &[(b(SAND), 1)], seconds: 1.0 },
    // The centrifuge: four uranium ore and a steel casing make a fuel cell (2 MW for 150 s in a reactor).
    MachineRecipe {
        category: Enrichment,
        inputs: &[(b(URANIUM_ORE), 4), (STEEL_PLATE, 1)],
        outputs: &[(FUEL_CELL, 1)],
        seconds: 10.0,
    },
    // Gold science (assembler only): the pack of the chemical era, and the kit that makes Mk5.
    MachineRecipe {
        category: Assembly,
        inputs: &[(PLASTIC, 2), (BATTERY, 3), (PROCESSOR, 2)],
        outputs: &[(GOLD_PACK, 3)],
        seconds: 20.0,
    },
    MachineRecipe {
        category: Assembly,
        inputs: &[(SERVO, 2), (PROCESSOR, 1), (LUBRICANT_BARREL, 1)],
        outputs: &[(GOLD_KIT, 4)],
        seconds: 5.0,
    },
    // The blast furnace on crushed ore (Ore Crushing): one crushed ore for one, like the smelter, so an ore gives steel
    // at 1.5 times the raw rate.
    MachineRecipe {
        category: Blasting,
        inputs: &[(CRUSHED_IRON, 2), (b(COAL_ORE), 1), (QUICKLIME, 1)],
        outputs: &[(STEEL_INGOT, 1), (b(SLAG), 1)],
        seconds: 4.0,
    },
    // Washed iron, the same two for one (Ore Washing).
    MachineRecipe {
        category: Blasting,
        inputs: &[(WASHED_IRON, 2), (b(COAL_ORE), 1), (QUICKLIME, 1)],
        outputs: &[(STEEL_INGOT, 1), (b(SLAG), 1)],
        seconds: 4.0,
    },
    // Compute (Wafers): ultra-pure water is filled in the chemical plant (two units of piped water and a sand to
    // filter them), the chip fab etches a wafer from silicon, acid and pure water and gives both shells back, then
    // builds an AI accelerator from wafers, processors and plastic.
    MachineRecipe {
        category: Chemistry,
        inputs: &[(EMPTY_BARREL, 1), (b(SAND), 1)],
        outputs: &[(PURE_WATER_BARREL, 1)],
        seconds: 3.0,
    },
    MachineRecipe {
        category: Fabrication,
        inputs: &[(SILICON, 2), (ACID_BARREL, 1), (PURE_WATER_BARREL, 1)],
        outputs: &[(WAFER, 1), (EMPTY_BARREL, 2)],
        seconds: 8.0,
    },
    MachineRecipe {
        category: Fabrication,
        inputs: &[(WAFER, 2), (PROCESSOR, 2), (PLASTIC, 1)],
        outputs: &[(AI_ACCELERATOR, 1)],
        seconds: 20.0,
    },
];

/// The last table `MACHINE_RECIPES` joins, battery chemistry: acid cells filled in the chemical plant
/// (`ACID_BATTERY_ROW`; one barrel fills two and its shell comes back), and lye leached from wood ash with a unit of
/// water (`LYE_ROW`), the electrolyte of the assembler's alkaline cells, as sulfur gives acid.
pub(super) const CELLS: &[MachineRecipe] = &[
    MachineRecipe {
        category: Chemistry,
        inputs: &[(ALUMINIUM_PLATE, 2), (COPPER_WIRE, 8), (ACID_BARREL, 1)],
        outputs: &[(BATTERY, 2), (EMPTY_BARREL, 1)],
        seconds: 6.0,
    },
    MachineRecipe {
        category: Chemistry,
        inputs: &[(WOOD_ASH, 2), (EMPTY_BARREL, 1)],
        outputs: &[(LYE_BARREL, 1)],
        seconds: 3.0,
    },
];
