//! Doors and wall ladders (`block/house.rs`, `shape/mod.rs`):
//! - Placing a closed door builds a full 1×2 flat door (`DOOR_LOWER_BASE` + `DOOR_UPPER_BASE`), consuming 1 item.
//! - `Action::ToggleDoor` swaps both halves of a 1×2 door between closed and open (preserving facing and half),
//!   and still swings legacy stacked doors (`shape == 0`).
//! - Breaking either half of a 1×2 door removes both halves together and drops 1 closed door.
//! - Placing a ladder attaches it flat against the clicked wall (or inherits the facing of a ladder below/above).
//!
//! Invariants: only the world changes (the core's block/shape store, `block_changed`), plus one `SimEvent::DoorMoved`
//! per door cell for the sound. A closed door is solid, so the view refuses to close one on a body (`interaction.rs`).
//! To add a door: a closed and an open block in `house.rs` and the pair in `block::toggled`.

use crate::action::Action;
use crate::block::{self, BlockId, AIR, LADDER, SOLID};
use crate::factory::DIRS;
use crate::math::{IVec3, Vec3};
use crate::physics::Aabb;
use crate::shape;
use crate::sim::{PlayerId, Sim, SimEvent};
use crate::Game;

/// How many legacy (`shape == 0`) doors above and below the clicked one swing with it.
const STACK_REACH: i32 = 3;
const UP: IVec3 = IVec3::new(0, 1, 0);

impl Sim {
    /// Places a 1×2 flat door (`door`) with its lower half at `pos` and upper half at `pos + UP`,
    /// exterior face turned toward the placing player (`(facing + 2) & 3`).
    pub(crate) fn put_door(&mut self, player: PlayerId, pos: IVec3, door: BlockId, facing: u8) -> bool {
        let top = pos + UP;
        let old_lo = self.world.block_anywhere_or_generate(pos);
        let old_hi = self.world.block_anywhere_or_generate(top);
        if !block::replaceable(old_lo) || !block::replaceable(old_hi) {
            return false;
        }
        let dir = (facing + 2) & 3;
        if !self.world.set_shaped_anywhere(pos, door, shape::door_lower(dir)) {
            return false;
        }
        if !self.world.set_shaped_anywhere(top, door, shape::door_upper(dir)) {
            self.world.set_block_anywhere(pos, old_lo);
            return false;
        }
        self.events.push(SimEvent::BlockPlaced { player, pos, block: door });
        self.block_changed(pos, old_lo);
        self.block_changed(top, old_hi);
        true
    }

    /// Removes the paired upper or lower half when one cell of a 1×2 door is broken (`action/blocks.rs`).
    pub(crate) fn remove_door_twin(&mut self, pos: IVec3, id: BlockId, old_shape: u8) {
        let Some((dir, upper)) = shape::door_part(old_shape) else { return };
        let twin = if upper { pos - UP } else { pos + UP };
        let want = if upper { shape::door_lower(dir) } else { shape::door_upper(dir) };
        if self.world.block_anywhere_or_generate(twin) == id && self.world.shape_anywhere(twin) == want {
            self.world.set_block_anywhere(twin, AIR);
            self.block_changed(twin, id);
            self.settlements.broken(twin, id);
        }
    }

    /// Places a flat wall-mounted ladder at `pos` pressed against `against` (or inheriting an adjacent ladder/wall).
    pub(crate) fn put_ladder(&mut self, player: PlayerId, pos: IVec3, facing: u8, against: IVec3) -> bool {
        let old = self.world.block_anywhere_or_generate(pos);
        if !block::replaceable(old) {
            return false;
        }
        let wall = against - pos;
        let dir = DIRS
            .iter()
            .position(|&d| d == wall)
            .map(|i| i as u8)
            .or_else(|| {
                (self.world.block_anywhere_or_generate(against) == LADDER)
                    .then(|| shape::ladder_dir(self.world.shape_anywhere(against)))
                    .flatten()
            })
            .or_else(|| {
                let nb = self.world.block_anywhere_or_generate(pos + DIRS[(facing & 3) as usize]);
                (SOLID[nb as usize] && !block::is_door(nb)).then_some(facing & 3)
            })
            .or_else(|| {
                (0..4u8).find(|&d| {
                    let nb = self.world.block_anywhere_or_generate(pos + DIRS[d as usize]);
                    SOLID[nb as usize] && !block::is_door(nb)
                })
            })
            .unwrap_or(facing & 3);
        if !self.world.set_shaped_anywhere(pos, LADDER, shape::ladder_shape(dir)) {
            return false;
        }
        self.events.push(SimEvent::BlockPlaced { player, pos, block: LADDER });
        self.block_changed(pos, old);
        true
    }

    /// Swings the door at `pos` and its paired half (or legacy stacked doors); nothing if `pos` is not a door.
    pub(crate) fn toggle_door(&mut self, pos: IVec3) {
        let id = self.world.block_anywhere_or_generate(pos);
        let Some(to) = block::toggled(id) else { return };
        let s = self.world.shape_anywhere(pos);
        if !self.swing(pos, id, to, s) {
            return;
        }
        if let Some((dir, upper)) = shape::door_part(s) {
            let twin = if upper { pos - UP } else { pos + UP };
            let twin_shape = if upper { shape::door_lower(dir) } else { shape::door_upper(dir) };
            if self.world.block_anywhere_or_generate(twin) == id && self.world.shape_anywhere(twin) == twin_shape {
                self.swing(twin, id, to, twin_shape);
            }
            return;
        }
        for step in [1, -1] {
            for k in 1..=STACK_REACH {
                let at = pos + IVec3::new(0, k * step, 0);
                let ns = self.world.shape_anywhere(at);
                if self.world.block_anywhere_or_generate(at) != id || !self.swing(at, id, to, ns) {
                    break;
                }
            }
        }
    }

    /// Replaces the door `from` at `at` with `to`, preserving `s`; false if the world refused.
    fn swing(&mut self, at: IVec3, from: BlockId, to: BlockId, s: u8) -> bool {
        if !self.world.set_shaped_anywhere(at, to, s) {
            return false;
        }
        self.events.push(SimEvent::DoorMoved { pos: at, block: to });
        self.block_changed(at, from);
        true
    }
}

impl Game {
    /// The use button on a door (crouching places against it instead): swings it once per press, unless closing it
    /// would shut it on the player's own body. Returns whether the click was used up.
    pub(crate) fn use_door(&mut self) -> bool {
        if !self.using {
            return false;
        }
        if self.door_use_down {
            self.using = false;
            return true;
        }
        if self.body().input.crouch {
            return false;
        }
        let Some(hit) = self.target.filter(|h| block::toggled(h.id).is_some()) else { return false };
        self.door_use_down = true;
        self.using = false;
        let body = self.body().aabb();
        let shuts_on_body = block::is_open_door(hit.id)
            && (-STACK_REACH..=STACK_REACH).any(|k| {
                let at = hit.block + IVec3::new(0, k, 0);
                let cell = Aabb { min: at.as_vec3(), max: at.as_vec3() + Vec3::new(1.0, 1.0, 1.0) };
                self.sim.world.get_block(at) == Some(hit.id) && cell.intersects(&body)
            });
        if !shuts_on_body {
            self.act(Action::ToggleDoor { pos: hit.block });
        }
        true
    }
}

#[cfg(test)]
mod tests;
