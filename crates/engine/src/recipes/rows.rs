//! Indices into `MACHINE_RECIPES` that research locks or that tests and specs name (rows are appended, never moved).

/// Rows research locks: the gear (Mechanics), bricks and quicklime (Masonry), the assembler's.
pub const GEAR_RECIPE: u16 = 8;
pub const BRICK_RECIPE: u16 = 9;
pub const QUICKLIME_RECIPE: u16 = 10;
/// The assembler's rows (Assembly): motor, concrete, red and green packs, green kits, belts.
pub const ASSEMBLY_RECIPES: [u16; 6] = [11, 12, 13, 14, 15, 30];
/// The blast furnace's row and the constructor's steel plate and beam (Steelmaking).
pub const STEEL_RECIPES: [u16; 3] = [16, 17, 18];
/// Blue science pack and blue kit, made by assemblers only.
pub const BLUE_RECIPES: [u16; 2] = [19, 20];
/// The crusher's two ore rows and slag row, and the smelter's rows for the crushed ore (Ore Crushing).
pub const CRUSH_RECIPES: [u16; 5] = [21, 22, 23, 24, 25];
/// The arc furnace's silicon and the assembler's circuit (Electronics).
pub const ELECTRONICS_RECIPES: [u16; 2] = [26, 27];
/// Violet science pack and violet kit, made by assemblers only.
pub const VIOLET_RECIPES: [u16; 2] = [28, 29];
/// The drone chain, made by assemblers only: processor (Processors), servo and actuator (Robotics), drone cell
/// (Drone Power), guidance module (Navigation), drone (Construction Drones).
pub const DRONE_RECIPES: [u16; 6] = [31, 32, 33, 34, 35, 36];
/// Aluminium (Bauxite Processing): the crusher's bauxite row, the electrolytic cell's ingot, the constructor's plate
/// and the assembler's battery.
pub const BAUXITE_RECIPES: [u16; 4] = [37, 38, 39, 40];
/// The assembler's cargo drone (Cargo Drones).
pub const CARGO_RECIPE: u16 = 41;
/// The constructor's empty barrel (Oil Processing).
pub const BARREL_MACHINE_RECIPE: u16 = 42;
/// The refinery's Distil and the cracker's Crack (Refining).
pub const DISTIL_RECIPE: u16 = 43;
pub const CRACK_RECIPE: u16 = 44;
/// The chemical plant's plastic (Plastics), and its acid and lubricant (Acid and Lubricants).
pub const PLASTIC_RECIPE: u16 = 45;
pub const ACID_RECIPE: u16 = 46;
pub const LUBRICANT_RECIPE: u16 = 47;
/// The electrolyser's hydrogen and oxygen (Electrolysis).
pub const ELECTROLYSE_RECIPE: u16 = 48;
/// Ore Washing: the washer's three rows, the smelter's two and the cell's row for washed ore, the crusher's tailings.
pub const WASH_RECIPES: [u16; 7] = [49, 50, 51, 52, 53, 54, 55];
/// The centrifuge's fuel cell (Nuclear Power).
pub const ENRICH_RECIPE: u16 = 56;
/// The assembler's gold science pack (Gold Science) and gold kit (Mk5 Machines).
pub const GOLD_RECIPES: [u16; 2] = [57, 58];
/// The blast furnace's steel from crushed iron (Ore Crushing).
pub const BLAST_CRUSHED_RECIPE: u16 = 59;
/// The blast furnace's steel from washed iron (Ore Washing).
pub const BLAST_WASHED_RECIPE: u16 = 60;
/// Compute: the chemical plant's pure water (Wafers), the chip fab's wafer (Wafers) and AI accelerator (Accelerators).
pub const PURE_WATER_RECIPE: u16 = 61;
pub const WAFER_RECIPE: u16 = 62;
pub const ACCELERATOR_RECIPE: u16 = 63;
/// Orbit (Rocketry; the rows of `orbit.rs`): the assembler's light frame, engine, fuel tank and avionics, the chemical plant's
/// rocket fuel and the launch site's rocket.
pub const ROCKET_PART_RECIPES: [u16; 4] = [64, 65, 66, 67];
pub const ROCKET_FUEL_RECIPE: u16 = 68;
pub const ROCKET_RECIPE: u16 = 69;
pub const SURVEY_SATELLITE_RECIPE: u16 = 70;
/// Orbital Comms: the assembler's comms satellite and the launch site's rocket for it.
pub const COMMS_SATELLITE_RECIPES: [u16; 2] = [71, 72];
/// Orbital Power: the assembler's power satellite and the launch site's rocket for it.
pub const POWER_SATELLITE_RECIPES: [u16; 2] = [73, 74];
/// Orbital Science: the assembler's science satellite and the launch site's rocket for it.
pub const SCIENCE_SATELLITE_RECIPES: [u16; 2] = [75, 76];
/// Drop Pods: the assembler's drop pod.
pub const DROP_POD_RECIPE: u16 = 77;
/// `automate.rs`: the constructor's planks and sticks (ungated), then the assembler's pole and lamp and box (ungated), long
/// pole, solar panel, accumulator, underpass and rail, each unlocked with its hand recipe.
pub const LONG_POLE_ROW: u16 = 81;
pub const SOLAR_PANEL_ROW: u16 = 82;
pub const ACCUMULATOR_ROW: u16 = 83;
pub const UNDERPASS_ROW: u16 = 86;
pub const RAIL_ROW: u16 = 87;
/// The decor set's rows (`decor.rs`, tech Architecture): `DECOR_ROWS` after the ruins' row 135; then `refit::REFIT_LATER`.
pub const DECOR_FIRST: u16 = 136;
#[cfg(test)]
pub const DECOR_ROWS: u16 = 14;
/// The Pigments tech's rows (`dye.rs`), after `refit::REFIT_LATER`'s five (rows 150 to 154): the plant's blue and ten mixes
/// (`DYE_FIRST` on), then the assembler's eleven tints, in `HUES` order. `REFIT_LATER` is full: a tier added later goes in a
/// table after `dye::DYE`.
pub const DYE_FIRST: u16 = 155;
pub const DYE_ROWS: u16 = 22;
/// The first eleven rows of `DYE_ROWS` are the chemical plant's.
pub const DYE_PLANT_ROWS: u16 = 11;
/// Stained glass (`glass.rs`, Glass Kiln): sixteen hues in `block/glass.rs` order (5 primary + 11 mixed).
pub const GLASS_FIRST: u16 = 177;
pub const GLASS_ROWS: u16 = 16;
/// Primary hues (Red, Green, Black, White) unlock with Glass; Yellow (sulfur) and the 11 mixed hues unlock with Pigments.
pub const GLASS_PRIMARY_COUNT: u16 = 4;
/// Natural gas (`gas.rs`, CHEM-GAS): gas plant sweetening (193), steam reforming (194), ethane cracking (195), LPG
/// cracking (196), and ethylene polymerisation to plastic (197).
pub const GAS_PROCESS_RECIPE: u16 = 193;
pub const REFORM_RECIPE: u16 = 194;
pub const ETHANE_CRACK_RECIPE: u16 = 195;
pub const LPG_CRACK_RECIPE: u16 = 196;
pub const POLYETHYLENE_RECIPE: u16 = 197;
/// Direct Sand (200..216) and Quartz (216..232) stained glass batches in the Glass Kiln (`glass.rs`, after `REFIT_SEISMIC`).
pub const GLASS_RAW_FIRST: u16 = 200;
#[cfg(test)]
pub const GLASS_RAW_ROWS: u16 = 32;
/// Clay and kilns (`clay.rs`, after the raw stained glass): clay bricks in a furnace, then the kiln's terracotta,
/// porcelain, turquoise and amber tiles.
pub const CLAY_BRICK_ROW: u16 = 232;
pub const TERRACOTTA_ROW: u16 = 233;
pub const PORCELAIN_ROW: u16 = 234;
pub const TURQUOISE_ROW: u16 = 235;
pub const AMBER_ROW: u16 = 236;
// Rows 243–251 are the food processors' (`recipes/farm.rs`, `FOOD-SYM`, after `REFIT_POWER_BELT`): the Mill
// (243–245), wood ash (246), the Dairy (247) and the Abattoir (248–251).
/// The acid battery in the chemical plant (`CELLS` in `machine_later.rs`, after the food rows; Acids, Lye and Lubricants).
pub const ACID_BATTERY_ROW: u16 = 252;
/// Lye from wood ash in the chemical plant (`CELLS`), the alkaline battery's electrolyte (Acids, Lye and Lubricants).
pub const LYE_ROW: u16 = 253;
// Rows 254 and 255 are the Fish House's, white and oily fish (`FISH_MACHINES` in `recipes/farm.rs`, after `CELLS`).
/// Camp Stove cooking rows (`COOKING_RECIPES` in `recipes/cooking.rs`, after `FISH_MACHINES`).
pub const COOK_POTATO_ROW: u16 = 256;
/// Legacy dyed-concrete assembler rows (136..141 in `DECOR`, 166..177 in `DYE`), kept at their indices for old-save
/// machines but retired from new play in favour of spray-painting concrete in place (`L-COLOUR`).
pub const fn is_retired_recipe(row: u16) -> bool {
    (row >= DECOR_FIRST && row < DECOR_FIRST + 5) || (row >= DYE_FIRST + DYE_PLANT_ROWS && row < DYE_FIRST + DYE_ROWS)
}
// Rows 88 on are the upgrader's, one per tier (`refit.rs`; research locks them by category, `Research::locked_by`).
