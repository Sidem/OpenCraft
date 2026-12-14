//! Material softness table for outer-edge blob tiling (`mesher/blob`) and walkable 1-block soft hills (`player.rs`).
//!
//! Hard materials (stone, granite, basalt, sandstone, ores, bricks, concrete, planks, machines) have softness `0.0`
//! and render as crisp 90° cubes. Softer natural grounds (dirt/turf, clay/kaolin, sand) round smoothly along outer
//! edges bordering air or water, and 1-block height steps on soft ground are walkable like stairs.
//! To add a soft material or tune rounding strength: adjust `SOFT_EARTH`, `SOFT_CLAY`, `SOFT_SAND` or `SOFTNESS`
//! (the per-axis displacement cap lives in `mesher/blob`: `MAX_DISP`).

use super::{
    BlockId, CLAY, DARK_SAND, DARK_SOIL, DIRT, GRASS, GREEN_SAND, GREEN_SOIL, KAOLIN, OIL_SAND, PALE_SAND, PALE_SOIL,
    RUSTY_SAND, RUSTY_SOIL, SAND, TABLE_LEN,
};

/// Outer-edge smoothing scale (`λ`) for cohesive earth/turf (dirt, grass, stained soils): ~0.28 edge bevel.
pub const SOFT_EARTH: f32 = 1.10;
/// Outer-edge smoothing scale (`λ`) for plastic clay/kaolin beds: ~0.33 edge bevel.
pub const SOFT_CLAY: f32 = 1.30;
/// Outer-edge smoothing scale (`λ`) for loose granular sand (sand, stained sands, oil sand): ~0.38 edge bevel.
pub const SOFT_SAND: f32 = 1.50;

/// Per-block outer-edge softness (`0.0` = hard crisp cube).
pub const SOFTNESS: [f32; TABLE_LEN] = {
    let mut t = [0.0; TABLE_LEN];
    t[DIRT as usize] = SOFT_EARTH;
    t[GRASS as usize] = SOFT_EARTH;
    t[RUSTY_SOIL as usize] = SOFT_EARTH;
    t[DARK_SOIL as usize] = SOFT_EARTH;
    t[GREEN_SOIL as usize] = SOFT_EARTH;
    t[PALE_SOIL as usize] = SOFT_EARTH;
    t[CLAY as usize] = SOFT_CLAY;
    t[KAOLIN as usize] = SOFT_CLAY;
    t[SAND as usize] = SOFT_SAND;
    t[RUSTY_SAND as usize] = SOFT_SAND;
    t[DARK_SAND as usize] = SOFT_SAND;
    t[GREEN_SAND as usize] = SOFT_SAND;
    t[PALE_SAND as usize] = SOFT_SAND;
    t[OIL_SAND as usize] = SOFT_SAND;
    t
};

/// True for soft natural ground (grass, dirt, stained soils, clay, kaolin, sand) whose outer edges smooth organically
/// and whose single-block height steps can be walked up smoothly like stairs.
#[inline]
pub const fn is_soft_ground(b: BlockId) -> bool {
    (b as usize) < TABLE_LEN && SOFTNESS[b as usize] > 0.0
}
