//! Torches: a torch stands in an empty cell on top of a solid block (`TORCH`) or mounted to the side of a solid
//! wall (`WALL_TORCH_N..=WALL_TORCH_W`), and drops as a `TORCH` item when its supporting block goes. Core rules
//! through `Sim::block`/`set_block_anywhere`, so they hold in unloaded chunks and on every peer. How much light a
//! torch gives is `light.rs`'s business.

use crate::block::{
    wall_torch_for_normal, BlockId, AIR, SOLID, TORCH, WALL_TORCH_E, WALL_TORCH_N, WALL_TORCH_S, WALL_TORCH_W,
};
use crate::math::{IVec3, Vec3};
use crate::sim::{PlayerId, Sim, SimEvent};

const UP: IVec3 = IVec3::new(0, 1, 0);
const DOWN: IVec3 = IVec3::new(0, -1, 0);

/// Neighbours that depend on a solid block at `pos`: the floor torch above, plus the four wall torches clinging to it.
const DEPENDENTS: [(IVec3, BlockId); 5] = [
    (UP, TORCH),
    (IVec3::new(0, 0, 1), WALL_TORCH_N),
    (IVec3::new(-1, 0, 0), WALL_TORCH_E),
    (IVec3::new(0, 0, -1), WALL_TORCH_S),
    (IVec3::new(1, 0, 0), WALL_TORCH_W),
];

impl Sim {
    /// Which torch block (`TORCH` or `WALL_TORCH_*`) fits in `pos` when placed against `against`, or `None`.
    pub(crate) fn torch_block_for(&mut self, pos: IVec3, against: IVec3) -> Option<BlockId> {
        if self.block(pos) != AIR {
            return None;
        }
        let normal = pos - against;
        if let Some(wall) = wall_torch_for_normal(normal) {
            if SOLID[self.block(against) as usize] {
                return Some(wall);
            }
        }
        if normal != DOWN && SOLID[self.block(pos - UP) as usize] {
            return Some(TORCH);
        }
        None
    }

    /// Places a floor or wall-mounted torch at `pos` against `against` (`Action::PlaceBlock`).
    pub(crate) fn put_torch(&mut self, player: PlayerId, pos: IVec3, against: IVec3) -> bool {
        let Some(block) = self.torch_block_for(pos, against) else {
            return false;
        };
        if !self.world.set_block_anywhere(pos, block) {
            return false;
        }
        self.events.push(SimEvent::BlockPlaced { player, pos, block });
        self.block_changed(pos, AIR);
        true
    }

    /// After the block at `pos` changed: any floor or wall torch supported by it drops if `pos` is no longer solid.
    pub(super) fn torch_support_changed(&mut self, pos: IVec3) {
        if SOLID[self.block(pos) as usize] {
            return;
        }
        for (offset, expected) in DEPENDENTS {
            let cell = pos + offset;
            if self.block(cell) != expected || !self.world.set_block_anywhere(cell, AIR) {
                continue;
            }
            let center = cell.as_vec3() + Vec3::new(0.5, 0.4, 0.5);
            self.events.push(SimEvent::Dropped {
                pos: center,
                vel: Vec3::new(0.0, 1.0, 0.0),
                item: TORCH.into(),
                count: 1,
            });
            self.block_changed(cell, expected);
        }
    }
}

#[cfg(test)]
mod tests;
