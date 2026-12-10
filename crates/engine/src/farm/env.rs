//! Deterministic field environment helpers (`FARM-FIELD` & `FARM-HARVEST`): lateral water-channel seepage (up to
//! [`WATER_SEEP_RADIUS`] blocks), flooded rice paddy detection, overhead sky/glass exposure scanning, and daily
//! ATMOS rain − evapotranspiration moisture updates.

use crate::block::{self, BlockId};
use crate::math::IVec3;
use crate::weather::{Atmosphere, Climate, Reading};
use crate::world::World;
use crate::worldgen::WORLD_HEIGHT;

/// Horizontal Manhattan radius (blocks) over which a dug water channel raises adjacent farmland moisture by seepage.
pub const WATER_SEEP_RADIUS: i32 = 3;
/// Vertical blocks scanned above a field to compute overhead sky exposure / shade.
pub const SKY_SCAN_HEIGHT: i32 = 32;

#[inline]
pub(super) fn is_water_block(b: BlockId) -> bool {
    block::LIQUID[b as usize]
}

/// True if any water block sits at the same ground level `p.y` within Manhattan distance [`WATER_SEEP_RADIUS`]
/// (representing lateral capillary seepage from dug irrigation channels or ponds).
pub(super) fn has_water_seepage(world: &mut World, p: IVec3) -> bool {
    for dz in -WATER_SEEP_RADIUS..=WATER_SEEP_RADIUS {
        let rem = WATER_SEEP_RADIUS - dz.abs();
        for dx in -rem..=rem {
            if dx == 0 && dz == 0 {
                continue;
            }
            if is_water_block(world.block_anywhere_or_generate(IVec3::new(p.x + dx, p.y, p.z + dz))) {
                return true;
            }
        }
    }
    false
}

/// Sky light transmitted to the top of farmland at `p` (`0..=1000`), reading blocks deterministically.
pub(super) fn column_sky_exposure(world: &mut World, p: IVec3) -> u32 {
    let top = (p.y + SKY_SCAN_HEIGHT).min(WORLD_HEIGHT - 1);
    let mut exposure = 1000u32;
    for y in (p.y + 1)..=top {
        let b = world.block_anywhere_or_generate(IVec3::new(p.x, y, p.z));
        if b == block::AIR
            || super::greenhouse::is_glazing(b)
            || is_water_block(b)
            || block::PLANT[b as usize]
            || matches!(b, block::GROW_LIGHT | block::HEATER | block::SPRINKLER)
        {
            continue;
        }
        if block::is_leaves(b) {
            exposure = exposure.min(400);
        } else if block::OPAQUE[b as usize] || block::SOLID[b as usize] {
            return 0;
        }
    }
    exposure
}

/// Computes next daily soil moisture (`50..=1000`) from ATMOS weather, evapotranspiration, greenhouse enclosure,
/// and channel/paddy water. Enclosed greenhouses block outdoor rain and halve evapotranspiration.
#[allow(clippy::too_many_arguments)]
pub(super) fn next_day_moisture(
    world: &World,
    atmosphere: &Atmosphere,
    center: IVec3,
    tick: u64,
    moisture: u16,
    cells: u16,
    water_edges: u16,
    enclosed: bool,
) -> u16 {
    let reading = Reading::at(atmosphere, world.generator(), center.x, center.y, center.z);
    let climate = Climate::at(world.generator(), center.x, center.z);
    let temp_t = climate.day_mean(center.y, tick).max(0);
    // Evapotranspiration increases with warmth and dry air (0..1000 humidity); halved inside sealed greenhouses.
    let dry = (1000 - reading.humidity.clamp(100, 1000)) as u32;
    let raw_evap = (20 + (temp_t as u32) / 3) * (300 + dry) / 800;
    let evap = if enclosed { raw_evap / 2 } else { raw_evap };
    let rain_gain = if enclosed {
        0
    } else if !reading.snow && reading.sky.precip > 0 {
        60 + (reading.sky.precip.min(1000) * 180) / 1000
    } else if !reading.snow && climate.moisture > 0 {
        // Baseline humid-biome dew/showers before ATMOS rains directly overhead.
        (climate.moisture as u32 / 12).min(45)
    } else {
        0
    };
    let mut m = i32::from(moisture) + rain_gain as i32 - evap as i32;
    // Passive water channels pull moisture toward 780; flooded rice paddies pull toward 980.
    if cells > 0 && water_edges > 0 {
        let flooded = water_edges > cells;
        let target = if flooded { 980 } else { 780 };
        let strength = (i32::from(water_edges) * 100 / i32::from(cells)).clamp(25, 100);
        if m < target {
            m += (target - m) * strength / 115;
        }
    }
    m.clamp(50, 1000) as u16
}
