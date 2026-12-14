//! The rendered shape of the targeted block, so the host can outline what the player sees as well as the cell.
//! Soft ground (`mesher/blob`) pulls its corners in; everything else is its cube and gets no extra outline.

use wasm_bindgen::prelude::*;

use crate::block::AIR;
use crate::math::IVec3;
use crate::mesher::blob;
use crate::Game;

#[wasm_bindgen]
impl Game {
    /// The targeted block's 8 rendered corner offsets from its cube corners (`ix | iy << 1 | iz << 2`, x, y, z each:
    /// 24 floats), or empty when it renders as its plain cube.
    pub fn target_corners(&self) -> Vec<f32> {
        if !self.sim.world.soft_blocks() {
            return Vec::new();
        }
        let Some(t) = self.target else { return Vec::new() };
        let world = &self.sim.world;
        blob::block_corners(|dx, dy, dz| {
            let p = t.block + IVec3::new(dx, dy, dz);
            (world.get_block(p).unwrap_or(AIR), world.get_shape(p) != 0)
        })
        .map_or_else(Vec::new, |c| c.iter().flatten().copied().collect())
    }
}
