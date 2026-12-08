//! The shape and the look of water for the mesher (presentation only: nothing here is core state).
//!
//! A water block's surface is not a flat plane at its level: each top corner gets a height in sixteenths of a
//! block (`corner_drop` reads the four cells around the corner, like Minecraft), so a spreading flow thins out
//! smoothly and neighbouring cells share their edge heights. That is also why a face between two liquid cells
//! is never needed: the surface is continuous, and nothing can be seen through a step.
//!
//! A cell's own height (`height`): a source 15/16, flowing water 13/16 for level 7 down to 1/16 for level 1,
//! and a full block where more water lies above (falling water, the depths of a pool).
//!
//! Every liquid vertex carries, instead of AO and a texture layer (all water uses one tile, `u_waterLayer`):
//! bits 21..22 the low two bits of its `drop` (sixteenths below the top of its block, 0..15),
//! bits 23..24 the `kind` of water, bits 25..27 its flow direction (`dir`, eighths of a turn from +X towards
//! +Z), bits 28..29 the high two bits of the drop. The shader (`render/shaders.ts`, `WATER`) reads them.
//!
//! Invariants: only reads the padded cells around `p` (one cell of border), so a chunk meshes alone.
//! To add a kind of water look: a `KIND_*` below, its rule in `look`, its case in the shader.

use super::blob::{self, SOFTNESS};
use super::{emit_quad, pidx, CORNER_BITS, KEY_FLAG, KEY_LAYER, KEY_LIQUID, N, P, P2};
use crate::block::{block_of_wet, flow_level, BlockId, AIR, ICE, LIQUID, OPAQUE};
use crate::chunk::Chunk;

/// Still water: no slope, nothing falls in.
pub const KIND_STILL: u32 = 0;
/// Water running down a gentle slope: it drifts along `dir`.
pub const KIND_LAMINAR: u32 = 1;
/// Rapids and splashes: a steep drop, or beside a waterfall's foot. White water.
pub const KIND_TURBULENT: u32 = 2;
/// A waterfall: flowing water with water above it.
pub const KIND_FALLING: u32 = 3;

/// A block in sixteenths.
const FULL: i32 = 16;
/// Heights from this weigh more in a corner's average, so a pool's surface stays level out to its edge.
const DEEP: i32 = 13;
const DEEP_WEIGHT: i32 = 8;
/// A drop (the steepest slope across a cell) of at least this many sixteenths is rapids.
const STEEP: i32 = 9;

/// Overlays waterlogged cells (`Chunk::wets`, `world/waterlog.rs`) from the 3×3×3 neighbourhood onto
/// the mesher's padded block grid so water faces, surface corners and flow looks draw seamlessly around them.
/// Fast path: zero work when none of the 27 chunks holds any waterlogged cell.
pub(super) fn overlay_wet(n: &[&Chunk; 27], pad: &mut [BlockId]) {
    for dz in 0..3usize {
        for dy in 0..3usize {
            for dx in 0..3usize {
                let wets = n[dx + dy * 3 + dz * 9].wets();
                if wets.is_empty() {
                    continue;
                }
                for &(idx, level) in wets {
                    let (lx, lz, ly) = ((idx & 31) as usize, ((idx >> 5) & 31) as usize, (idx >> 10) as usize);
                    let px = match dx {
                        0 if lx == N - 1 => 0,
                        1 => lx + 1,
                        2 if lx == 0 => N + 1,
                        _ => continue,
                    };
                    let py = match dy {
                        0 if ly == N - 1 => 0,
                        1 => ly + 1,
                        2 if ly == 0 => N + 1,
                        _ => continue,
                    };
                    let pz = match dz {
                        0 if lz == N - 1 => 0,
                        1 => lz + 1,
                        2 if lz == 0 => N + 1,
                        _ => continue,
                    };
                    pad[pidx(px, py, pz)] = block_of_wet(level);
                }
            }
        }
    }
}

/// The surface height of liquid block `b` in sixteenths of a block when open to the air above it.
pub fn height(b: BlockId) -> u32 {
    match flow_level(b) {
        None => 15,
        Some(level) => 2 * u32::from(level) - 1,
    }
}

/// How far below the top of its block the surface corner (`hx`, `hz` each ±1, the corner's side of cell `p`) sits,
/// in sixteenths (0..=15): the average height of the cells sharing the corner, deep water and falling water
/// pulling it up and air pulling it down, with walls leaving it alone.
pub(super) fn corner_drop(pad: &[BlockId], p: usize, hx: isize, hz: isize) -> u32 {
    let at = |dx: isize, dz: isize| (p as isize + dx + dz * P as isize) as usize;
    let (mut sum, mut weight) = (0, 0);
    for c in [p, at(hx, 0), at(0, hz), at(hx, hz)] {
        let b = pad[c];
        if OPAQUE[b as usize] {
            continue;
        }
        if !LIQUID[b as usize] {
            weight += 1;
        } else if LIQUID[pad[c + P2] as usize] || pad[c + P2] == ICE {
            return 0;
        } else {
            let h = height(b) as i32;
            let w = if h >= DEEP { DEEP_WEIGHT } else { 1 };
            sum += h * w;
            weight += w;
        }
    }
    (FULL - ((sum + weight / 2) / weight).max(1)) as u32
}

/// The tile data of the liquid cell `p`: its kind and flow direction, packed as `kind | dir << 2`.
pub(super) fn look(pad: &[BlockId], p: usize) -> u32 {
    if falls(pad, p) {
        return KIND_FALLING;
    }
    let sides = [1, -1, P as isize, -(P as isize)].map(|o| (p as isize + o) as usize);
    let [east, west, south, north] = sides.map(|s| cell_height(pad, s, p));
    let (gx, gz) = (west - east, north - south); // towards the lower side
    let splash = sides.iter().any(|&s| falls(pad, s));
    let kind = match (gx.abs() + gz.abs(), splash) {
        (0, false) => KIND_STILL,
        (m, s) if s || m >= STEEP => KIND_TURBULENT,
        _ => KIND_LAMINAR,
    };
    kind | direction(gx, gz) << 2
}

/// Like [`look`], safe when `p` sits on the X/Z padding border (`px` or `pz` in `{0, P - 1}`):
/// sides outside `pad` are treated as flat (same height as `p`, non-falling) instead of wrapping rows.
fn look_border(pad: &[BlockId], p: usize, px: usize, pz: usize) -> u32 {
    if falls(pad, p) {
        return KIND_FALLING;
    }
    let self_h = cell_height(pad, p, p);
    let mut splash = false;
    let mut side = |cond: bool, off: isize| -> i32 {
        if !cond {
            return self_h;
        }
        let s = (p as isize + off) as usize;
        splash |= falls(pad, s);
        cell_height(pad, s, p)
    };
    let east = side(px + 1 < P, 1);
    let west = side(px > 0, -1);
    let south = side(pz + 1 < P, P as isize);
    let north = side(pz > 0, -(P as isize));
    let (gx, gz) = (west - east, north - south);
    let kind = match (gx.abs() + gz.abs(), splash) {
        (0, false) => KIND_STILL,
        (m, s) if s || m >= STEEP => KIND_TURBULENT,
        _ => KIND_LAMINAR,
    };
    kind | direction(gx, gz) << 2
}

/// The height of cell `c` as a slope sees it from cell `from`: water its height (a full block if water lies above),
/// a wall or air resting on something the same as `from` (no slope), air over a drop nothing.
fn cell_height(pad: &[BlockId], c: usize, from: usize) -> i32 {
    let b = pad[c];
    if LIQUID[b as usize] {
        return if LIQUID[pad[c + P2] as usize] { FULL } else { height(b) as i32 };
    }
    if OPAQUE[b as usize] || OPAQUE[pad[c - P2] as usize] {
        return cell_height(pad, from, from);
    }
    0
}

/// Falling water: flowing water with liquid above it, or a full water block falling over air/flowing water.
fn falls(pad: &[BlockId], p: usize) -> bool {
    let b = pad[p];
    if !LIQUID[b as usize] || !LIQUID[pad[p + P2] as usize] {
        return false;
    }
    if flow_level(b).is_some() {
        return true;
    }
    let below = pad[p - P2];
    below == crate::block::AIR || flow_level(below).is_some()
}

/// The direction of a slope as one of eight turns (0 +X, 2 +Z, 4 -X, 6 -Z, odd ones between); 0 when flat.
fn direction(gx: i32, gz: i32) -> u32 {
    let (ax, az) = (gx.abs(), gz.abs());
    match (gx > 0, gz > 0) {
        _ if ax == 0 && az == 0 => 0,
        _ if 2 * az <= ax => {
            if gx > 0 {
                0
            } else {
                4
            }
        }
        _ if 2 * ax <= az => {
            if gz > 0 {
                2
            } else {
                6
            }
        }
        (true, true) => 1,
        (false, true) => 3,
        (false, false) => 5,
        (true, false) => 7,
    }
}

/// Extends the water surface over soft shoreline cells (sand, dirt, grass, clay) that sit at water level next to
/// surface water so rounded shoreline corners and peninsulas meet the animated water cleanly via the depth buffer
/// with zero square corners and zero floating gaps. Skips 1-block dams that border dry air on a cardinal side.
pub(super) fn emit_shore_overlap(
    pad: &[BlockId],
    pad_shapes: &[u8],
    has_shapes: bool,
    light: &[u8],
    liquid: &mut Vec<u32>,
    liquid_light: &mut Vec<u32>,
) {
    if !pad.iter().any(|&b| LIQUID[b as usize]) {
        return;
    }
    let shapes = has_shapes.then_some(pad_shapes);
    for y in 1..=N {
        for z in 1..=N {
            for x in 1..=N {
                let p = pidx(x, y, z);
                let b = pad[p];
                if SOFTNESS[b as usize] == 0.0 || (has_shapes && pad_shapes[p] != 0) {
                    continue;
                }
                // Never leak water into a 1-block dam bordering dry air at the same Y.
                let mut dry_air = false;
                for off in [1isize, -1, P as isize, -(P as isize)] {
                    let nb = pad[(p as isize + off) as usize];
                    if nb == AIR || (!OPAQUE[nb as usize] && !LIQUID[nb as usize]) {
                        dry_air = true;
                        break;
                    }
                }
                if dry_air {
                    continue;
                }
                let mut water_p = 0usize;
                let mut water_xz = (0usize, 0usize);
                let mut water_in = false;
                let mut max_sky = 0u8;
                let mut max_blk = 0u8;
                for dz in -1isize..=1 {
                    for dx in -1isize..=1 {
                        if dx == 0 && dz == 0 {
                            continue;
                        }
                        let q = (p as isize + dx + dz * P as isize) as usize;
                        let wb = pad[q];
                        if !LIQUID[wb as usize] {
                            continue;
                        }
                        let above = pad[q + P2];
                        if LIQUID[above as usize] || OPAQUE[above as usize] || above == ICE {
                            continue;
                        }
                        let qx = (x as isize + dx) as usize;
                        let qz = (z as isize + dz) as usize;
                        let inside = (1..=N).contains(&qx) && (1..=N).contains(&qz);
                        if water_p == 0 || (inside && !water_in) {
                            water_p = q;
                            water_xz = (qx, qz);
                            water_in = inside;
                        }
                        let l = light[q + P2];
                        max_sky = max_sky.max(l & 15);
                        max_blk = max_blk.max(l >> 4);
                    }
                }
                if water_p == 0 {
                    continue;
                }
                let (_, any_displaced) = blob::top_corners(pad, shapes, x - 1, y, z - 1);
                if !any_displaced {
                    continue;
                }
                let fallback_drop = (FULL - height(pad[water_p]) as i32).max(1) as u32;
                let w_light = max_sky | (max_blk << 4);
                let mut corners = 0u64;
                // Corner order matches `FACES[2]` (+Y: u = z, v = x): (-z,-x), (+z,-x), (+z,+x), (-z,+x).
                for (i, (sx, sz)) in [(-1isize, -1isize), (-1, 1), (1, 1), (1, -1)].into_iter().enumerate() {
                    let drop = shore_corner_drop(pad, p, sx, sz, fallback_drop);
                    let k = (u32::from(w_light) << 2) | (drop & 3) | ((drop >> 2) << 10);
                    corners |= u64::from(k) << (i * CORNER_BITS);
                }
                let water_look = u64::from(if water_in {
                    look(pad, water_p)
                } else {
                    look_border(pad, water_p, water_xz.0, water_xz.1)
                });
                let key = KEY_FLAG | (1 << KEY_LIQUID) | (water_look << KEY_LAYER) | corners;
                emit_quad(
                    (liquid, liquid_light),
                    2,
                    (1, 2, 0),
                    y as u32,
                    ((z - 1) as u32, (x - 1) as u32),
                    (1, 1),
                    (key, 0, 0),
                );
            }
        }
    }
}

/// Like [`corner_drop`], returning `fallback` when all 4 cells around the corner are opaque (landward side).
fn shore_corner_drop(pad: &[BlockId], p: usize, hx: isize, hz: isize, fallback: u32) -> u32 {
    let at = |dx: isize, dz: isize| (p as isize + dx + dz * P as isize) as usize;
    let (mut sum, mut weight) = (0, 0);
    for c in [p, at(hx, 0), at(0, hz), at(hx, hz)] {
        let b = pad[c];
        if OPAQUE[b as usize] {
            continue;
        }
        if !LIQUID[b as usize] {
            weight += 1;
        } else if LIQUID[pad[c + P2] as usize] || pad[c + P2] == ICE {
            return 0;
        } else {
            let h = height(b) as i32;
            let w = if h >= DEEP { DEEP_WEIGHT } else { 1 };
            sum += h * w;
            weight += w;
        }
    }
    if weight == 0 {
        fallback
    } else {
        (FULL - ((sum + weight / 2) / weight).max(1)) as u32
    }
}

#[cfg(test)]
mod tests;
