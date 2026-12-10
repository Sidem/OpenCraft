//! Which blocks can hold water alongside themselves (`world/waterlog.rs`, `sim/water.rs`), and the
//! conversion between a cell's sparse waterlog byte (`0` dry, `1..=7` `FLOW_1..=FLOW_7`, `8` `WATER`)
//! and its effective `BlockId`.
//!
//! Only `Render::None` (instanced) blocks belong in [`WATERLOGGABLE`]: the chunk mesher's `overlay_wet`
//! overwrites waterlogged cells in `pad` with liquid, so a chunk-meshed block would stop drawing when wet.
//! Multi-block waterloggable machines (`LONG_POLE`, `WATER_WHEEL`) also waterlog their `MACHINE_PART` cells.

use super::{
    BlockId, AIR, BELT, BELT_EJECTOR, CABLE, FAST_BELT, FIBRE_NODE, FILTER, FLOW_1, FLOW_7, LIFT, LONG_POLE, MERGER,
    PIPE, POLE, POWER_BELT, PUMP, RAMP_DOWN, RAMP_UP, SENSOR, SPLITTER, UNDERPASS_IN, UNDERPASS_OUT, WATER,
    WATER_WHEEL,
};

/// Instanced (`Render::None`) blocks that can hold water alongside themselves: belts/lifts/underpasses/routers,
/// ejectors, sensors, power/data lines and poles, pipes, pumps, and water wheels. Outlets (`OUTLET`) are allowed in
/// water without waterlogging so they keep sealing basin walls (`factory::cell_free_for`). Dry machines are refused
/// in water.
const WATERLOGGABLE: &[BlockId] = &[
    BELT,
    FAST_BELT,
    RAMP_UP,
    RAMP_DOWN,
    LIFT,
    UNDERPASS_IN,
    UNDERPASS_OUT,
    POWER_BELT,
    BELT_EJECTOR,
    SPLITTER,
    FILTER,
    MERGER,
    SENSOR,
    POLE,
    CABLE,
    LONG_POLE,
    FIBRE_NODE,
    PIPE,
    PUMP,
    WATER_WHEEL,
];

/// Whether `id` can hold water in the same cell (`world/waterlog.rs`).
#[inline]
pub const fn waterloggable(id: BlockId) -> bool {
    let mut i = 0;
    while i < WATERLOGGABLE.len() {
        if WATERLOGGABLE[i] == id {
            return true;
        }
        i += 1;
    }
    false
}

/// Waterlog level representing a full water source (`WATER`); `1..=7` represent `FLOW_1..=FLOW_7`, `0` is dry.
pub const WET_SOURCE: u8 = 8;

/// Converts a liquid block to its waterlog level (`8` for `WATER`, `1..=7` for `FLOW_1..=FLOW_7`, `0` otherwise).
#[inline]
pub const fn wet_of(id: BlockId) -> u8 {
    if id == WATER {
        WET_SOURCE
    } else if id >= FLOW_1 && id <= FLOW_7 {
        (id - FLOW_1 + 1) as u8
    } else {
        0
    }
}

/// Converts a waterlog level (`1..=8`) back to its liquid block (`AIR` for `0`).
#[inline]
pub const fn block_of_wet(level: u8) -> BlockId {
    if level == WET_SOURCE {
        WATER
    } else if level >= 1 && level <= 7 {
        FLOW_1 + (level as BlockId - 1)
    } else {
        AIR
    }
}
