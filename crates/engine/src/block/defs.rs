//! The block table: one `BlockDef` row per block id, in id order (`BASE_DEFS`), joined with the decor set's rows
//! (`decor.rs`) and the coal miner's into `DEFS`. Ids and the row type live in `mod.rs`; the row builders in `make.rs`.
//! To add a block: its id in `mod.rs` (or a set file), then its row here at the end of `BASE_DEFS` (or the set's table).

use super::bed::BED_DEFS;
use super::clay::CLAY_DEFS;
use super::coal_miner::COAL_MINER_DEFS;
use super::ejector::EJECTOR_DEFS;
use super::elevator::ELEVATOR_DEFS;
use super::farm::FARM_DEFS;
use super::forester::FORESTER_DEFS;
use super::gas::GAS_DEFS;
use super::glass::STAINED_GLASS_DEFS;
use super::grader::GRADER_DEFS;
use super::house::HOUSE_DEFS;
use super::ice::ICE_DEFS;
use super::kiln::KILN_DEFS;
use super::led::LED_DEFS;
use super::make::{self, all, cube, frame, liquid, machine, ore, pillar};
use super::merger::MERGER_DEFS;
use super::placed_logs::PLACED_LOG_DEFS;
use super::power_belt::POWER_BELT_DEFS;
use super::rope::ROPE_DEFS;
use super::sign::SIGN_DEFS;
use super::spring::SPRING_DEFS;
use super::stove::STOVE_DEFS;
use super::street::STREET_DEFS;
use super::thumper::THUMPER_DEFS;
use super::tints::TINT_DEFS;
use super::trees::TREES_DEFS;
use super::wall_torch::WALL_TORCH_DEFS;
use super::weather_station::WEATHER_STATION_DEFS;
use super::woods::WOODS_DEFS;
use super::*;

/// Every block's row: the base table, then the decor set's, the coal miner's, the house set's, the ejector's, the sign's
/// and the forester's.
pub(crate) const DEFS: [BlockDef; BLOCK_COUNT] = crate::join::join(&[
    &BASE_DEFS,
    &DECOR_DEFS,
    &COAL_MINER_DEFS,
    &HOUSE_DEFS,
    &EJECTOR_DEFS,
    &SIGN_DEFS,
    &FORESTER_DEFS,
    &TREES_DEFS,
    &WOODS_DEFS,
    &MERGER_DEFS,
    &LED_DEFS,
    &STREET_DEFS,
    &TINT_DEFS,
    &STAINED_GLASS_DEFS,
    &GAS_DEFS,
    &THUMPER_DEFS,
    &KILN_DEFS,
    &CLAY_DEFS,
    &ELEVATOR_DEFS,
    &WEATHER_STATION_DEFS,
    &GRADER_DEFS,
    &ROPE_DEFS,
    &ICE_DEFS,
    &SPRING_DEFS,
    &PLACED_LOG_DEFS,
    &WALL_TORCH_DEFS,
    &POWER_BELT_DEFS,
    &FARM_DEFS,
    &BED_DEFS,
    &STOVE_DEFS,
]);

const BASE_DEFS: [BlockDef; BASE_COUNT] = [
    BlockDef {
        name: "Air",
        render: Render::None,
        solid: false,
        break_time: 0.0,
        faces: all(0),
        drop: AIR,
        sound: sound::STONE,
        placeable: false,
        light: 0,
    },
    cube("Stone", 1.1, all(tex::STONE), STONE, sound::STONE),
    cube("Dirt", 0.45, all(tex::DIRT), DIRT, sound::DIRT),
    cube("Grass", 0.5, pillar(tex::GRASS_SIDE, tex::GRASS_TOP, tex::DIRT), DIRT, sound::GRASS),
    cube("Sand", 0.45, all(tex::SAND), SAND, sound::SAND),
    cube("Log", 0.9, pillar(tex::LOG_SIDE, tex::LOG_TOP, tex::LOG_TOP), LOG, sound::WOOD),
    BlockDef {
        name: "Leaves",
        render: Render::Cutout,
        solid: true,
        break_time: 0.2,
        faces: all(tex::LEAVES),
        drop: LEAVES,
        sound: sound::LEAVES,
        placeable: true,
        light: 0,
    },
    ore("Coal Ore", all(tex::COAL_ORE), COAL_ORE),
    ore("Iron Ore", all(tex::IRON_ORE), IRON_ORE),
    ore("Copper Ore", all(tex::COPPER_ORE), COPPER_ORE),
    BlockDef { placeable: false, ..cube("Bedrock", -1.0, all(tex::BEDROCK), BEDROCK, sound::STONE) },
    cube("Spent Rock", 0.7, all(tex::SPENT_ROCK), SPENT_ROCK, sound::STONE),
    machine("Conveyor Belt", false, 0.3, pillar(tex::FRAME, tex::BELT_TOP, tex::FRAME), BELT),
    machine("Miner Mk1", true, 0.8, pillar(tex::MINER_SIDE, tex::MINER_TOP, tex::FRAME), MINER),
    BlockDef {
        sound: sound::WOOD,
        ..machine("Storage Box", true, 0.7, pillar(tex::BOX_SIDE, tex::BOX_TOP, tex::BOX_TOP), STORAGE)
    },
    BlockDef {
        sound: sound::STONE,
        ..machine("Smelter", true, 1.0, pillar(tex::SMELTER_SIDE, tex::SMELTER_TOP, tex::SMELTER_TOP), SMELTER)
    },
    machine("Constructor", true, 0.8, pillar(tex::CONSTRUCTOR_SIDE, tex::CONSTRUCTOR_TOP, tex::FRAME), CONSTRUCTOR),
    machine("Splitter", false, 0.4, pillar(tex::FRAME, tex::SPLITTER_TOP, tex::FRAME), SPLITTER),
    machine("Filter", false, 0.4, pillar(tex::FRAME, tex::FILTER_TOP, tex::FRAME), FILTER),
    // Ramps from older worlds: plain belts now (slopes come from placement), so they drop a belt.
    BlockDef {
        drop: BELT,
        ..machine("Belt Ramp Up", false, 0.3, pillar(tex::RAMP_UP_SIDE, tex::BELT_TOP, tex::FRAME), RAMP_UP)
    },
    BlockDef {
        drop: BELT,
        ..machine("Belt Ramp Down", false, 0.3, pillar(tex::RAMP_DOWN_SIDE, tex::BELT_TOP, tex::FRAME), RAMP_DOWN)
    },
    machine("Belt Lift", false, 0.4, pillar(tex::LIFT_SIDE, tex::FRAME, tex::FRAME), LIFT),
    machine("Underpass", false, 0.4, pillar(tex::UNDERPASS_IN_SIDE, tex::BELT_TOP, tex::FRAME), UNDERPASS_IN),
    // The old separate exit: worlds from before one underpass piece hold it; it drops the new piece.
    BlockDef {
        placeable: false,
        drop: UNDERPASS_IN,
        ..machine(
            "Underpass Exit",
            false,
            0.4,
            pillar(tex::UNDERPASS_OUT_SIDE, tex::BELT_TOP, tex::FRAME),
            UNDERPASS_OUT,
        )
    },
    machine("Coal Generator", true, 0.8, pillar(tex::GENERATOR_SIDE, tex::GENERATOR_TOP, tex::FRAME), GENERATOR),
    machine("Power Pole", false, 0.3, pillar(tex::POLE_SIDE, tex::FRAME, tex::FRAME), POLE),
    machine("Research Lab", true, 0.8, pillar(tex::LAB_SIDE, tex::LAB_TOP, tex::FRAME), LAB),
    machine("Miner Mk2", true, 0.8, pillar(tex::MINER_MK2_SIDE, tex::MINER_TOP, tex::FRAME), MINER_MK2),
    machine("Belt Mk2", false, 0.3, pillar(tex::FRAME, tex::FAST_BELT_TOP, tex::FRAME), FAST_BELT),
    BlockDef {
        name: "Sapling",
        render: Render::Plant,
        solid: false,
        break_time: 0.1,
        faces: all(tex::SAPLING),
        drop: SAPLING,
        sound: sound::LEAVES,
        placeable: true,
        light: 0,
    },
    cube("Granite", 1.5, all(tex::GRANITE), GRANITE, sound::STONE),
    cube("Sandstone", 0.8, all(tex::SANDSTONE), SANDSTONE, sound::STONE),
    cube("Basalt", 1.6, all(tex::BASALT), BASALT, sound::STONE),
    ore("Limestone", all(tex::LIMESTONE), LIMESTONE),
    ore("Quartz Ore", all(tex::QUARTZ_ORE), QUARTZ_ORE),
    BlockDef { render: Render::Cutout, ..cube("Glass", 0.3, all(tex::GLASS), GLASS, sound::STONE) },
    cube("Rusty Soil", 0.5, pillar(tex::RUSTY_GRASS_SIDE, tex::RUSTY_GRASS_TOP, tex::RUSTY_SOIL), DIRT, sound::GRASS),
    cube("Dark Soil", 0.5, pillar(tex::DARK_GRASS_SIDE, tex::DARK_GRASS_TOP, tex::DARK_SOIL), DIRT, sound::GRASS),
    cube(
        "Verdigris Soil",
        0.5,
        pillar(tex::GREEN_GRASS_SIDE, tex::GREEN_GRASS_TOP, tex::GREEN_SOIL),
        DIRT,
        sound::GRASS,
    ),
    cube("Pale Soil", 0.5, pillar(tex::PALE_GRASS_SIDE, tex::PALE_GRASS_TOP, tex::PALE_SOIL), DIRT, sound::GRASS),
    cube("Rusty Sand", 0.45, all(tex::RUSTY_SAND), SAND, sound::SAND),
    cube("Dark Sand", 0.45, all(tex::DARK_SAND), SAND, sound::SAND),
    cube("Verdigris Sand", 0.45, all(tex::GREEN_SAND), SAND, sound::SAND),
    cube("Pale Sand", 0.45, all(tex::PALE_SAND), SAND, sound::SAND),
    BlockDef { light: crate::light::LAMP_LIGHT, ..cube("Lamp", 0.4, all(tex::LAMP), LAMP, sound::METAL) },
    liquid("Water"),
    liquid("Flowing Water"),
    liquid("Flowing Water"),
    liquid("Flowing Water"),
    liquid("Flowing Water"),
    liquid("Flowing Water"),
    liquid("Flowing Water"),
    liquid("Flowing Water"),
    machine("Pump", true, 0.8, pillar(tex::PUMP_SIDE, tex::PUMP_TOP, tex::FRAME), PUMP),
    machine("Pipe", true, 0.3, all(tex::PIPE_WATER), PIPE),
    machine("Outlet", true, 0.5, pillar(tex::OUTLET_SIDE, tex::PUMP_TOP, tex::FRAME), OUTLET),
    machine("Quarry", true, 1.0, pillar(tex::QUARRY_SIDE, tex::QUARRY_TOP, tex::FRAME), QUARRY),
    BlockDef {
        name: "Torch",
        render: Render::Plant,
        solid: false,
        break_time: 0.05,
        faces: all(tex::TORCH),
        drop: TORCH,
        sound: sound::WOOD,
        placeable: true,
        light: crate::light::TORCH_LIGHT,
    },
    cube("Planks", 0.7, all(tex::PLANKS), PLANKS, sound::WOOD),
    frame("Ladder", 0.4, pillar(tex::LADDER, tex::LADDER_TOP, tex::LADDER_TOP), LADDER, sound::WOOD),
    cube("Stone Bricks", 1.3, all(tex::STONE_BRICKS), STONE_BRICKS, sound::STONE),
    machine("Assembler", true, 1.2, pillar(tex::ASSEMBLER_SIDE, tex::ASSEMBLER_TOP, tex::FRAME), ASSEMBLER),
    BlockDef { drop: AIR, placeable: false, ..machine("Machine Part", true, 1.2, all(tex::FRAME), MACHINE_PART) },
    cube("Concrete", 1.4, all(tex::CONCRETE), CONCRETE, sound::STONE),
    machine("Blast Furnace", true, 1.4, pillar(tex::BLAST_SIDE, tex::BLAST_TOP, tex::FRAME), BLAST_FURNACE),
    cube("Slag", 1.1, all(tex::SLAG), SLAG, sound::STONE),
    machine("Boiler", true, 1.4, pillar(tex::BOILER_SIDE, tex::BOILER_TOP, tex::FRAME), BOILER),
    machine("Steam Turbine", true, 1.4, pillar(tex::TURBINE_SIDE, tex::TURBINE_TOP, tex::FRAME), TURBINE),
    machine("Crusher", true, 1.3, pillar(tex::CRUSHER_SIDE, tex::CRUSHER_TOP, tex::FRAME), CRUSHER),
    machine("Silo", true, 1.4, pillar(tex::SILO_SIDE, tex::SILO_TOP, tex::FRAME), SILO),
    machine("Arc Furnace", true, 1.4, pillar(tex::ARC_SIDE, tex::ARC_TOP, tex::FRAME), ARC_FURNACE),
    machine("Power Cable", false, 0.1, all(tex::COPPER_WIRE), CABLE),
    machine("Solar Panel", true, 1.0, pillar(tex::SOLAR_SIDE, tex::SOLAR_TOP, tex::FRAME), SOLAR_PANEL),
    machine("Accumulator", true, 1.4, pillar(tex::ACCUMULATOR_SIDE, tex::ACCUMULATOR_TOP, tex::FRAME), ACCUMULATOR),
    machine("Sensor", true, 0.8, pillar(tex::FRAME, tex::CIRCUIT, tex::FRAME), SENSOR),
    machine("Drone Port", true, 1.4, pillar(tex::DRONE_PORT_SIDE, tex::DRONE_PORT_TOP, tex::FRAME), DRONE_PORT),
    ore("Bauxite Ore", all(tex::BAUXITE_ORE), BAUXITE_ORE),
    machine("Electrolytic Cell", true, 1.4, pillar(tex::CELL_SIDE, tex::CELL_TOP, tex::FRAME), ELECTROLYTIC_CELL),
    machine("Rail", false, 0.3, all(tex::RAIL), RAIL),
    machine("Loading Dock", false, 1.4, pillar(tex::DOCK_SIDE, tex::DOCK_LOAD_TOP, tex::FRAME), LOADING_DOCK),
    machine("Unloading Dock", false, 1.4, pillar(tex::DOCK_SIDE, tex::DOCK_UNLOAD_TOP, tex::FRAME), UNLOADING_DOCK),
    ore("Oil Sand", all(tex::OIL_SAND), OIL_SAND),
    ore("Uranium Ore", all(tex::URANIUM_ORE), URANIUM_ORE),
    machine("Pumpjack", true, 1.6, pillar(tex::PUMPJACK_SIDE, tex::PUMPJACK_TOP, tex::FRAME), PUMPJACK),
    machine("Refinery", true, 2.0, pillar(tex::REFINERY_SIDE, tex::REFINERY_TOP, tex::FRAME), REFINERY),
    machine("Cracker", true, 1.8, pillar(tex::CRACKER_SIDE, tex::CRACKER_TOP, tex::FRAME), CRACKER),
    machine("Chemical Plant", true, 1.8, pillar(tex::CHEM_SIDE, tex::CHEM_TOP, tex::FRAME), CHEMICAL_PLANT),
    machine("Diesel Generator", true, 1.8, pillar(tex::DIESEL_SIDE, tex::DIESEL_TOP, tex::FRAME), DIESEL_GENERATOR),
    machine("Electrolyser", true, 1.8, pillar(tex::ELECTROLYSER_SIDE, tex::ELECTROLYSER_TOP, tex::FRAME), ELECTROLYSER),
    machine("Ore Washer", true, 1.4, pillar(tex::WASHER_SIDE, tex::WASHER_TOP, tex::FRAME), WASHER),
    cube("Tailings", 0.9, all(tex::TAILINGS), TAILINGS, sound::STONE),
    machine("Research Center", true, 1.4, pillar(tex::CENTER_SIDE, tex::CENTER_TOP, tex::FRAME), RESEARCH_CENTER),
    machine("Water Wheel", true, 1.2, pillar(tex::PLANKS, tex::LOG_TOP, tex::FRAME), WATER_WHEEL),
    frame("Hoist Shaft", 0.6, pillar(tex::HOIST, tex::HOIST_TOP, tex::HOIST_TOP), HOIST, sound::METAL),
    machine("Hoist Winch", true, 1.4, pillar(tex::WINCH_SIDE, tex::FRAME, tex::FRAME), WINCH),
    machine("Centrifuge", true, 1.6, pillar(tex::CENTRIFUGE_SIDE, tex::CENTRIFUGE_TOP, tex::FRAME), CENTRIFUGE),
    machine("Nuclear Reactor", true, 2.4, pillar(tex::REACTOR_SIDE, tex::REACTOR_TOP, tex::FRAME), REACTOR),
    machine("Recycler", true, 1.6, pillar(tex::RECYCLER_SIDE, tex::RECYCLER_TOP, tex::FRAME), RECYCLER),
    machine("Chip Fab", true, 2.4, pillar(tex::FAB_SIDE, tex::FAB_TOP, tex::FRAME), CHIP_FAB),
    machine("Fibre Node", true, 0.8, pillar(tex::NODE_SIDE, tex::NODE_TOP, tex::FRAME), FIBRE_NODE),
    machine("Datacenter", true, 2.8, pillar(tex::DC_SIDE, tex::DC_TOP, tex::FRAME), DATACENTER),
    machine("Cooling Tower", true, 2.6, pillar(tex::TOWER_SIDE, tex::TOWER_TOP, tex::FRAME), COOLING_TOWER),
    machine("AI Lab", true, 2.4, pillar(tex::AI_SIDE, tex::AI_TOP, tex::FRAME), AI_LAB),
    machine("Optimizer", true, 2.4, pillar(tex::OPT_SIDE, tex::OPT_TOP, tex::FRAME), OPTIMIZER),
    machine("Laser Emitter", true, 1.6, pillar(tex::EMIT_SIDE, tex::EMIT_TOP, tex::FRAME), LASER_EMITTER),
    machine("Laser Receiver", true, 1.6, pillar(tex::RECV_SIDE, tex::RECV_TOP, tex::FRAME), LASER_RECEIVER),
    machine("Laser Mirror", true, 1.2, pillar(tex::MIRROR, tex::FRAME, tex::FRAME), LASER_MIRROR),
    machine("Data Receiver", true, 1.6, pillar(tex::DATA_SIDE, tex::DATA_TOP, tex::FRAME), DATA_RECEIVER),
    machine("Swarm Hub", true, 2.4, pillar(tex::HUB_SIDE, tex::HUB_TOP, tex::FRAME), SWARM_HUB),
    machine("Launch Site", true, 3.0, pillar(tex::LAUNCH_SIDE, tex::LAUNCH_TOP, tex::FRAME), LAUNCH_SITE),
    machine("Rectenna", true, 2.0, pillar(tex::RECTENNA_SIDE, tex::RECTENNA_TOP, tex::FRAME), RECTENNA),
    machine("Ground Station", true, 2.4, pillar(tex::GROUND_SIDE, tex::GROUND_TOP, tex::FRAME), GROUND_STATION),
    machine("Long-Distance Pole", true, 1.6, pillar(tex::POLE_SIDE, tex::FRAME, tex::FRAME), LONG_POLE),
    machine("Pod Launcher", true, 2.4, pillar(tex::POD_SIDE, tex::POD_LAUNCH_TOP, tex::FRAME), POD_LAUNCHER),
    machine("Landing Pad", true, 2.0, pillar(tex::POD_SIDE, tex::POD_PAD_TOP, tex::FRAME), LANDING_PAD),
    machine("Upgrader", true, 1.4, pillar(tex::ASSEMBLER_SIDE, tex::STEEL, tex::FRAME), UPGRADER),
    machine("Town Depot", true, 2.0, pillar(tex::PLANKS, tex::STONE_BRICKS, tex::FRAME), TOWN_DEPOT),
    BlockDef {
        placeable: false,
        ..cube("Birch Log", 0.9, pillar(tex::BIRCH_SIDE, tex::LOG_TOP, tex::LOG_TOP), LOG, sound::WOOD)
    },
    make::leaves("Birch Leaves", tex::BIRCH_LEAVES, LEAVES),
    make::leaves("Pine Needles", tex::PINE_LEAVES, LEAVES),
    cube("Cactus", 0.4, pillar(tex::CACTUS_SIDE, tex::CACTUS_TOP, tex::CACTUS_TOP), CACTUS, sound::LEAVES),
    BlockDef {
        placeable: false,
        ..cube("Dead Log", 0.9, pillar(tex::DEAD_SIDE, tex::LOG_TOP, tex::LOG_TOP), LOG, sound::WOOD)
    },
    make::sapling("Birch Sapling", tex::BIRCH_SAPLING, BIRCH_SAPLING),
    make::sapling("Pine Sapling", tex::PINE_SAPLING, PINE_SAPLING),
    make::rusted("Rusted Plating", all(tex::RUST_PLATE), 1.2),
    make::rusted("Rusted Machine", pillar(tex::RUST_MACHINE, tex::RUST_PLATE, tex::RUST_PLATE), 1.6),
    make::rusted("Rusted Girder", all(tex::RUST_GIRDER), 1.0),
    make::rusted("Logbook", pillar(tex::LOGBOOK_SIDE, tex::LOGBOOK_TOP, tex::LOGBOOK_TOP), -1.0),
    make::rusted("Vault Door", all(tex::VAULT_DOOR), -1.0),
];
