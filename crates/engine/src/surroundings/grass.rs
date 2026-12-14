//! Nearby lit turf cells around the camera for GPU-instanced 3D grass blades (`web/src/render/grass.ts`).
//! Presentation only: reads loaded chunks, cached light, bare sod and cleared cover; never generates chunks or touches
//! core state. Polled by the host when the camera moves or on a quiet interval (`Game::grass_cells`).
//!
//! Output layout (`Vec<u32>`):
//! - words `0..3`: origin `(ox, oy, oz)` as `i32` bit patterns (`eye.floor() - 32`).
//! - words `3..`: up to [`MAX_CELLS`] packed turf cells, four `u32` each (`RGBA32UI` texture in `grass.ts`):
//!   - word 0: bits `0..7` `x - ox` (`0..=64`), bits `7..14` `y - oy`, bits `14..21` `z - oz`,
//!     bits `21..29` light byte at `(x, y + 1, z)` (`sky | block << 4`), bits `29..32` tone class (`0..=7`).
//!   - word 1..=3: packed signed `i8` corner offsets `(c00, c10, c01, c11)` in 1/100th block for X, Y, Z of the
//!     smoothed top face (`mesher/blob`), so every 3D grass blade hugs curved hills and edges without floating.

use crate::block::{is_soft_ground, is_turf, BlockId, AIR, DARK_SOIL, GREEN_SOIL, PALE_SOIL, RUSTY_SOIL};
use crate::chunk::{index, CHUNK_SHIFT, CHUNK_SIZE};
use crate::math::{sort_small_by_key, IVec3, Vec3};
use crate::mesher::blob;
use crate::world::World;
use crate::worldgen::{Biome, WORLD_HEIGHT};

/// Horizontal and vertical reach around the camera, in blocks (fits within `0..=64` around `eye - 32`).
pub const RADIUS: i32 = 28;
pub const VERT: i32 = 24;
/// Maximum grass blocks returned (fits in a 64 × 64 `R32UI` texture on the GPU).
pub const MAX_CELLS: usize = 4096;
/// Same sky-light threshold `mesher/face_layer.rs` uses to draw turf green.
const GREEN_SKY: u8 = 8;
/// Top face (`+Y`) bit in `Chunk::bares` (`mesher::FACES` index 2).
const TOP_FACE_BIT: u8 = 1 << 2;

/// Collects nearby lit, open, non-cleared, grown turf blocks around `eye` for the instanced grass pass.
/// Inside grazed livestock pens (`stock`), blade density scales down smoothly with pasture cover (0 chunk remeshes).
pub fn grass_cells(world: &mut World, stock: &crate::stock::Stock, eye: Vec3) -> Vec<u32> {
    let center = eye.floor();
    let (ox, oy, oz) = (center.x - 32, center.y - 32, center.z - 32);
    let min_x = center.x - RADIUS;
    let max_x = center.x + RADIUS;
    let min_y = (center.y - VERT).max(0);
    let max_y = (center.y + VERT).min(WORLD_HEIGHT - 2);
    let min_z = center.z - RADIUS;
    let max_z = center.z + RADIUS;
    if min_y > max_y {
        return vec![ox as u32, oy as u32, oz as u32]; // the camera is far above or below the world
    }

    // Visit overlapping loaded chunks nearest-first so dense multi-level terrain always keeps the closest turf.
    let (cx0, cx1) = (min_x >> CHUNK_SHIFT, max_x >> CHUNK_SHIFT);
    let (cy0, cy1) = (min_y >> CHUNK_SHIFT, max_y >> CHUNK_SHIFT);
    let (cz0, cz1) = (min_z >> CHUNK_SHIFT, max_z >> CHUNK_SHIFT);
    let (ecx, ecy, ecz) = (center.x >> CHUNK_SHIFT, center.y >> CHUNK_SHIFT, center.z >> CHUNK_SHIFT);
    let mut chunks: Vec<IVec3> = Vec::with_capacity(((cx1 - cx0 + 1) * (cy1 - cy0 + 1) * (cz1 - cz0 + 1)) as usize);
    for cy in cy0..=cy1 {
        for cz in cz0..=cz1 {
            for cx in cx0..=cx1 {
                chunks.push(IVec3::new(cx, cy, cz));
            }
        }
    }
    sort_small_by_key(&mut chunks, |c| {
        let (dx, dy, dz) = (c.x - ecx, c.y - ecy, c.z - ecz);
        dx * dx + dy * dy + dz * dz
    });

    let r2 = RADIUS * RADIUS;
    let mut raw: Vec<(i32, i32, i32, u8)> = Vec::with_capacity(2048);
    for c in chunks {
        if raw.len() >= MAX_CELLS {
            break;
        }
        let Some(chunk) = world.loaded_chunk(c) else { continue };
        if let Some(u) = chunk.as_uniform() {
            if !is_turf(u) {
                continue;
            }
        }
        let (bx, by, bz) = (c.x << CHUNK_SHIFT, c.y << CHUNK_SHIFT, c.z << CHUNK_SHIFT);
        let lx0 = (min_x - bx).max(0) as usize;
        let lx1 = (max_x - bx).min(CHUNK_SIZE - 1) as usize;
        let ly0 = (min_y - by).max(0) as usize;
        let ly1 = (max_y - by).min(CHUNK_SIZE - 1) as usize;
        let lz0 = (min_z - bz).max(0) as usize;
        let lz1 = (max_z - bz).min(CHUNK_SIZE - 1) as usize;
        let dense = chunk.dense();
        let uniform = chunk.get(0, 0, 0);
        let has_bares = !chunk.bares().is_empty();
        for lz in lz0..=lz1 {
            let wz = bz + lz as i32;
            let dz = wz - center.z;
            for lx in lx0..=lx1 {
                let wx = bx + lx as i32;
                let dx = wx - center.x;
                if dx * dx + dz * dz > r2 || world.is_cover_cleared(wx, wz) {
                    continue;
                }
                for ly in ly0..=ly1 {
                    let b = match dense {
                        Some(d) => d[index(lx, ly, lz)],
                        None => uniform,
                    };
                    if !is_turf(b) {
                        continue;
                    }
                    let wy = by + ly as i32;
                    if world.get_block(IVec3::new(wx, wy + 1, wz)) != Some(AIR) {
                        continue;
                    }
                    if has_bares && chunk.get_bare(lx, ly, lz) & TOP_FACE_BIT != 0 {
                        continue;
                    }
                    if let Some(scale) = stock.grass_height_scale_at(wx, wy, wz) {
                        if scale < 250 && (crate::math::hash3(911, wx, wy, wz) & 255) as u8 >= scale {
                            continue;
                        }
                    }
                    let tone = tone_of(b, world.generator().biome_at(wx, wz, wy));
                    raw.push((wx, wy, wz, tone));
                    if raw.len() >= MAX_CELLS {
                        break;
                    }
                }
                if raw.len() >= MAX_CELLS {
                    break;
                }
            }
            if raw.len() >= MAX_CELLS {
                break;
            }
        }
    }

    let mut out = Vec::with_capacity(3 + raw.len() * 4);
    out.push(ox as u32);
    out.push(oy as u32);
    out.push(oz as u32);
    for (wx, wy, wz, tone) in raw {
        let light = world.light_at(IVec3::new(wx, wy + 1, wz));
        if (light & 15) < GREEN_SKY {
            continue;
        }
        let packed = ((wx - ox) as u32 & 127)
            | (((wy - oy) as u32 & 127) << 7)
            | (((wz - oz) as u32 & 127) << 14)
            | (u32::from(light) << 21)
            | (u32::from(tone & 7) << 29);
        let [dx, dy, dz] = if world.soft_blocks() { pack_top_offsets(world, wx, wy, wz) } else { [0; 3] };
        out.extend_from_slice(&[packed, dx, dy, dz]);
    }
    out
}

/// Computes and packs the 4 top-face corner 3D offsets `[(0,0), (1,0), (0,1), (1,1)]` of turf block `(wx, wy, wz)`
/// into three `u32`s (`[dx, dy, dz]`, four signed `i8` bytes each in 1/100th block). Flat interior turf returns `[0; 3]`.
fn pack_top_offsets(world: &World, wx: i32, wy: i32, wz: i32) -> [u32; 3] {
    let mut blocks = [AIR; 18];
    let mut shaped = [false; 18];
    let mut all_flat = true;
    for dz in 0..3usize {
        for dy in 0..2usize {
            for dx in 0..3usize {
                let p = IVec3::new(wx + dx as i32 - 1, wy + dy as i32, wz + dz as i32 - 1);
                let b = world.get_block(p).unwrap_or(AIR);
                let s = world.get_shape(p) != 0;
                let idx = dx + dy * 3 + dz * 6;
                blocks[idx] = b;
                shaped[idx] = s;
                if dy == 0 {
                    if s || !is_soft_ground(b) {
                        all_flat = false;
                    }
                } else if s || b != AIR {
                    all_flat = false;
                }
            }
        }
    }
    if all_flat {
        return [0; 3];
    }
    let mut out = [0u32; 3];
    for (ci, (cx, cz)) in [(0usize, 0usize), (1, 0), (0, 1), (1, 1)].into_iter().enumerate() {
        let info = blob::corner_info(|ix, iy, iz| {
            let idx = (cx + ix) + iy * 3 + (cz + iz) * 6;
            (blocks[idx], shaped[idx])
        });
        for axis in 0..3 {
            let q = (info.off[axis] * 100.0).round_ties_even().clamp(-127.0, 127.0) as i8 as u8;
            out[axis] |= u32::from(q) << (ci * 8);
        }
    }
    out
}

fn tone_of(b: BlockId, biome: Biome) -> u8 {
    match b {
        RUSTY_SOIL => 3,
        DARK_SOIL => 4,
        GREEN_SOIL => 5,
        PALE_SOIL => 6,
        _ => match biome {
            Biome::Lowlands | Biome::Woodland | Biome::BambooForest | Biome::Redwoods => 1,
            Biome::Savanna | Biome::Desert | Biome::BasaltFields => 2,
            Biome::Boreal | Biome::Highlands => 7,
            Biome::Plains => 0,
        },
    }
}
