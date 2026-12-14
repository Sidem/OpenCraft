//! The machine table: which blocks are machines, of which `Kind`, with how many buffer slots and whether
//! right-click opens a panel. One row per kind first, in `Kind` order, then further blocks of an existing
//! kind (a filter is a router; a constructor and an assembler are processors, whose details are spec
//! rows: `process/specs.rs`).
//!
//! To add a machine block: a row here (a new kind also needs its `Kind` variant, in row order).

use super::lab::LAB_PACK_SLOTS;
use crate::block::{
    BlockId, ABATTOIR, ACCUMULATOR, AI_LAB, ARC_FURNACE, ASSEMBLER, BELT, BELT_EJECTOR, BLAST_FURNACE, BOILER, CABLE,
    CENTRIFUGE, CHEMICAL_PLANT, CHIP_FAB, COAL_MINER, CONSTRUCTOR, COOLING_TOWER, CRACKER, CRUSHER, DAIRY, DATACENTER,
    DATA_RECEIVER, DIESEL_GENERATOR, DRONE_PORT, ELECTROLYSER, ELECTROLYTIC_CELL, ELEVATOR_ANCHOR, FARM_DEPOT,
    FAST_BELT, FIBRE_NODE, FILTER, FISHING_PLATFORM, FISH_HOUSE, FORESTER, GAS_PLANT, GAS_TURBINE, GAS_WELL, GENERATOR,
    GLASS_KILN, GRAIN_SILO, GROUND_STATION, GROW_LIGHT, HEATER, LAB, LANDING_PAD, LASER_EMITTER, LASER_MIRROR,
    LASER_RECEIVER, LAUNCH_SITE, LIFT, LOADING_DOCK, LOGIC_BENCH, LONG_POLE, MERGER, MILL, MINER, MINER_MK2, OPTIMIZER,
    OUTLET, PASTURE_GATE, PIPE, POD_LAUNCHER, POLE, POWER_BELT, POWER_BREAKER, PUMP, PUMPJACK, QUARRY, RAIL, RAMP_DOWN,
    RAMP_UP, REACTOR, RECTENNA, RECYCLER, REFINERY, RESEARCH_CENTER, SENSOR, SILO, SITE_GRADER, SMELTER, SOLAR_PANEL,
    SPLITTER, SPRINKLER, STEAM_REFORMER, STORAGE, STOVE, SWARM_HUB, THUMPER, TOWN_DEPOT, TURBINE, UNDERPASS_IN,
    UNDERPASS_OUT, UNLOADING_DOCK, UPGRADER, WASHER, WATER_WHEEL, WEATHER_STATION, WELLHEAD_SEPARATOR, WINCH,
};
/// Machine kinds, in `MACHINES` order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Belt,
    Miner,
    Storage,
    Process,
    Router,
    Generator,
    Pole,
    Lab,
    Pipe,
    Quarry,
    Sensor,
    Rail,
    Node,
}

pub struct MachineDef {
    /// The block that is this machine (its name, textures and breaking come from `block.rs`).
    pub block: BlockId,
    pub kind: Kind,
    /// Item stacks per buffer: a box's slots, a miner's output. Belts carry items instead, and
    /// processors take theirs from their spec (0).
    pub slots: usize,
    /// Right-click opens its panel (`panel.rs`) instead of taking what it holds.
    pub panel: bool,
}

/// The machine table: first one row per kind, in `Kind` order (`Kind::def`), then further blocks of
/// an existing kind.
pub const MACHINES: [MachineDef; 98] = [
    MachineDef { block: BELT, kind: Kind::Belt, slots: 0, panel: false },
    MachineDef { block: MINER, kind: Kind::Miner, slots: 1, panel: true },
    MachineDef { block: STORAGE, kind: Kind::Storage, slots: 24, panel: true },
    MachineDef { block: SMELTER, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: SPLITTER, kind: Kind::Router, slots: 0, panel: false },
    MachineDef { block: GENERATOR, kind: Kind::Generator, slots: 1, panel: true },
    MachineDef { block: POLE, kind: Kind::Pole, slots: 0, panel: false },
    MachineDef { block: LAB, kind: Kind::Lab, slots: LAB_PACK_SLOTS, panel: true },
    MachineDef { block: PIPE, kind: Kind::Pipe, slots: 0, panel: false },
    MachineDef { block: QUARRY, kind: Kind::Quarry, slots: 4, panel: true },
    MachineDef { block: SENSOR, kind: Kind::Sensor, slots: 0, panel: true },
    MachineDef { block: RAIL, kind: Kind::Rail, slots: 0, panel: false },
    MachineDef { block: FIBRE_NODE, kind: Kind::Node, slots: 0, panel: false },
    MachineDef { block: FILTER, kind: Kind::Router, slots: 0, panel: true },
    MachineDef { block: MERGER, kind: Kind::Router, slots: 0, panel: false },
    MachineDef { block: RAMP_UP, kind: Kind::Belt, slots: 0, panel: false },
    MachineDef { block: RAMP_DOWN, kind: Kind::Belt, slots: 0, panel: false },
    MachineDef { block: LIFT, kind: Kind::Belt, slots: 0, panel: false },
    MachineDef { block: UNDERPASS_IN, kind: Kind::Belt, slots: 0, panel: false },
    MachineDef { block: UNDERPASS_OUT, kind: Kind::Belt, slots: 0, panel: false },
    MachineDef { block: POWER_BELT, kind: Kind::Belt, slots: 0, panel: false },
    MachineDef { block: CONSTRUCTOR, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: ASSEMBLER, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: BLAST_FURNACE, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: BOILER, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: TURBINE, kind: Kind::Process, slots: 0, panel: false },
    MachineDef { block: CRUSHER, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: SILO, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: ARC_FURNACE, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: DRONE_PORT, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: CABLE, kind: Kind::Pole, slots: 0, panel: false },
    MachineDef { block: LONG_POLE, kind: Kind::Pole, slots: 0, panel: false },
    MachineDef { block: SOLAR_PANEL, kind: Kind::Process, slots: 0, panel: false },
    MachineDef { block: ACCUMULATOR, kind: Kind::Process, slots: 0, panel: false },
    MachineDef { block: ELECTROLYTIC_CELL, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: LOADING_DOCK, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: UNLOADING_DOCK, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: PUMPJACK, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: REFINERY, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: CRACKER, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: CHEMICAL_PLANT, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: DIESEL_GENERATOR, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: ELECTROLYSER, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: WASHER, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: CENTRIFUGE, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: REACTOR, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: RECYCLER, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: CHIP_FAB, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: DATACENTER, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: COOLING_TOWER, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: AI_LAB, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: OPTIMIZER, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: LASER_EMITTER, kind: Kind::Process, slots: 0, panel: false },
    MachineDef { block: LASER_RECEIVER, kind: Kind::Process, slots: 0, panel: false },
    MachineDef { block: LASER_MIRROR, kind: Kind::Process, slots: 0, panel: false },
    MachineDef { block: DATA_RECEIVER, kind: Kind::Process, slots: 0, panel: false },
    MachineDef { block: SWARM_HUB, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: LAUNCH_SITE, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: RESEARCH_CENTER, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: WATER_WHEEL, kind: Kind::Process, slots: 0, panel: false },
    MachineDef { block: WINCH, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: RECTENNA, kind: Kind::Process, slots: 0, panel: false },
    MachineDef { block: GROUND_STATION, kind: Kind::Process, slots: 0, panel: false },
    MachineDef { block: POD_LAUNCHER, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: LANDING_PAD, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: UPGRADER, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: TOWN_DEPOT, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: COAL_MINER, kind: Kind::Miner, slots: 1, panel: true },
    MachineDef { block: BELT_EJECTOR, kind: Kind::Process, slots: 0, panel: false },
    MachineDef { block: FORESTER, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: GAS_WELL, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: WELLHEAD_SEPARATOR, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: GAS_PLANT, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: GAS_TURBINE, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: STEAM_REFORMER, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: THUMPER, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: GLASS_KILN, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: ELEVATOR_ANCHOR, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: WEATHER_STATION, kind: Kind::Process, slots: 0, panel: false },
    MachineDef { block: SITE_GRADER, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: MILL, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: GRAIN_SILO, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: FARM_DEPOT, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: SPRINKLER, kind: Kind::Process, slots: 0, panel: false },
    MachineDef { block: POWER_BREAKER, kind: Kind::Pole, slots: 0, panel: true },
    MachineDef { block: GROW_LIGHT, kind: Kind::Process, slots: 0, panel: false },
    MachineDef { block: HEATER, kind: Kind::Process, slots: 0, panel: false },
    MachineDef { block: PASTURE_GATE, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: DAIRY, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: ABATTOIR, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: FISHING_PLATFORM, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: FISH_HOUSE, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: LOGIC_BENCH, kind: Kind::Process, slots: 0, panel: true },
    MachineDef { block: STOVE, kind: Kind::Process, slots: 0, panel: true },
    // Legacy blocks: worlds from before tiers (`tiers.rs`) still hold them; nothing places them now.
    MachineDef { block: MINER_MK2, kind: Kind::Miner, slots: 1, panel: true },
    MachineDef { block: FAST_BELT, kind: Kind::Belt, slots: 0, panel: false },
    MachineDef { block: PUMP, kind: Kind::Pipe, slots: 0, panel: false },
    MachineDef { block: OUTLET, kind: Kind::Pipe, slots: 0, panel: false },
];

impl Kind {
    pub fn def(self) -> &'static MachineDef {
        &MACHINES[self as usize]
    }
}

/// The machine `block` is, if it is one.
pub fn machine(block: BlockId) -> Option<&'static MachineDef> {
    MACHINES.iter().find(|m| m.block == block)
}

/// Whether `placed` may be built in a cell holding `old`: always requires `block::replaceable(old)` (air or liquid),
/// and refuses liquid cells for dry machines (allowing non-machines, waterloggable blocks, and non-waterlogged
/// outlets so basin walls stay sealed).
pub fn cell_free_for(placed: BlockId, old: BlockId) -> bool {
    crate::block::replaceable(old)
        && (!crate::block::LIQUID[old as usize]
            || crate::block::waterloggable(placed)
            || placed == OUTLET
            || machine(placed).is_none())
}
