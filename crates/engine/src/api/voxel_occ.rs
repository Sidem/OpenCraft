//! Camera-centred 3D voxel occupancy volume (128×64×128 R8, GFX-VOXEL, presentation only).
//! Packs opaque blocks (`255`) and leaves (`128`) from already-loaded chunks for GPU DDA shadow & macro-AO tracing.
//! Never touches core state, saves or the state hash; polled only when the camera steps 16 blocks or a nearby chunk edits.

use wasm_bindgen::prelude::*;

use crate::block::{is_leaves, BlockId, OPAQUE};
use crate::chunk::{CHUNK_SHIFT, CHUNK_SIZE};
use crate::math::IVec3;
use crate::world::World;
use crate::Game;

pub const VOXEL_XZ: usize = 128;
pub const VOXEL_Y: usize = 64;

#[wasm_bindgen]
impl Game {
    /// Packs loaded blocks in `[ox..ox+128, oy..oy+64, oz..oz+128]` as `128*64*128` bytes (`x + z*128 + y*128*128`):
    /// `255` opaque solid, `128` leaves, `0` empty/transparent.
    pub fn voxel_occupancy(&self, ox: i32, oy: i32, oz: i32) -> Vec<u8> {
        pack_occupancy(&self.sim.world, ox, oy, oz)
    }
}

#[inline]
fn occ_byte(b: BlockId) -> u8 {
    if OPAQUE[b as usize] {
        255
    } else if is_leaves(b) {
        128
    } else {
        0
    }
}

pub(crate) fn pack_occupancy(world: &World, ox: i32, oy: i32, oz: i32) -> Vec<u8> {
    let mut out = vec![0u8; VOXEL_XZ * VOXEL_Y * VOXEL_XZ];
    let cx0 = ox >> CHUNK_SHIFT;
    let cx1 = (ox + VOXEL_XZ as i32 - 1) >> CHUNK_SHIFT;
    let cy0 = oy >> CHUNK_SHIFT;
    let cy1 = (oy + VOXEL_Y as i32 - 1) >> CHUNK_SHIFT;
    let cz0 = oz >> CHUNK_SHIFT;
    let cz1 = (oz + VOXEL_XZ as i32 - 1) >> CHUNK_SHIFT;

    for cy in cy0..=cy1 {
        let wy0 = (cy << CHUNK_SHIFT).max(oy);
        let wy1 = ((cy << CHUNK_SHIFT) + CHUNK_SIZE as i32).min(oy + VOXEL_Y as i32);
        for cz in cz0..=cz1 {
            let wz0 = (cz << CHUNK_SHIFT).max(oz);
            let wz1 = ((cz << CHUNK_SHIFT) + CHUNK_SIZE as i32).min(oz + VOXEL_XZ as i32);
            for cx in cx0..=cx1 {
                let wx0 = (cx << CHUNK_SHIFT).max(ox);
                let wx1 = ((cx << CHUNK_SHIFT) + CHUNK_SIZE as i32).min(ox + VOXEL_XZ as i32);
                let Some(chunk) = world.loaded_chunk(IVec3::new(cx, cy, cz)) else { continue };
                if let Some(b) = chunk.as_uniform() {
                    let v = occ_byte(b);
                    if v == 0 {
                        continue;
                    }
                    let x_start = (wx0 - ox) as usize;
                    let x_end = (wx1 - ox) as usize;
                    for wy in wy0..wy1 {
                        let y_off = ((wy - oy) as usize) * (VOXEL_XZ * VOXEL_XZ);
                        for wz in wz0..wz1 {
                            let row = y_off + ((wz - oz) as usize) * VOXEL_XZ;
                            out[row + x_start..row + x_end].fill(v);
                        }
                    }
                    continue;
                }
                let base_x = cx << CHUNK_SHIFT;
                let base_y = cy << CHUNK_SHIFT;
                let base_z = cz << CHUNK_SHIFT;
                for wy in wy0..wy1 {
                    let ly = (wy - base_y) as usize;
                    let y_off = ((wy - oy) as usize) * (VOXEL_XZ * VOXEL_XZ);
                    for wz in wz0..wz1 {
                        let lz = (wz - base_z) as usize;
                        let row = y_off + ((wz - oz) as usize) * VOXEL_XZ;
                        for wx in wx0..wx1 {
                            let v = occ_byte(chunk.get((wx - base_x) as usize, ly, lz));
                            if v != 0 {
                                out[row + (wx - ox) as usize] = v;
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{LEAVES, STONE};

    #[test]
    fn occupancy_packs_solid_and_leaves_at_exact_coords() {
        let mut world = World::new(7, 2);
        world.update_streaming(crate::math::Vec3::new(16.0, 64.0, 16.0), &[]);
        while world.work_step() {}
        let p_stone = IVec3::new(10, 70, 12);
        let p_leaf = IVec3::new(11, 70, 12);
        world.set_block(p_stone, STONE);
        world.set_block(p_leaf, LEAVES);
        let (ox, oy, oz) = (0, 50, 0);
        let occ = pack_occupancy(&world, ox, oy, oz);
        let at = |p: IVec3| {
            occ[((p.y - oy) as usize) * VOXEL_XZ * VOXEL_XZ + ((p.z - oz) as usize) * VOXEL_XZ + (p.x - ox) as usize]
        };
        assert_eq!(at(p_stone), 255);
        assert_eq!(at(p_leaf), 128);
    }
}
